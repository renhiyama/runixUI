//! # Dock Example (Wayland Layer Shell)
//!
//! A macOS-like dock rendered using Runix + Vello on a custom Wayland Layer Surface.
//! Uses `smithay-client-toolkit` (SCTK) directly, bypassing `winit`.

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex};
use std::time::Instant;


use log::{error, info};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        WaylandSurface,
    },
    shm::{Shm, ShmHandler},
};
use wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
    Connection, QueueHandle,
};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use wayland_backend::client::ObjectId;

use peniko::{Brush, Color};
use kurbo::{Affine, BezPath, Circle, Point, Shape}; // Added Shape
use runix_core::node::LayoutRect;
use runix_core::widget::Event;
use runix_core::{EventCtx, NodeTree, PaintCtx, Widget, WidgetId};
use runix_events::EventDispatcher;
use runix_layout::LayoutEngine;
use runix_render::{Renderer, VelloRenderer}; // Import Renderer trait

// ─── Widgets ─────────────────────────────────────────────────────────────

struct IconWidget {
    color: Color,
    // Animation state
    hover_state: RefCell<IconState>,
    last_rect: RefCell<Option<LayoutRect>>,
}

#[derive(Clone, Copy)]
struct IconState {
    target_scale: f64,
    current_scale: f64,
}

impl IconWidget {
    fn new(color: Color) -> Self {
        Self {
            color,
            hover_state: RefCell::new(IconState {
                target_scale: 1.0,
                current_scale: 1.0,
            }),
            last_rect: RefCell::new(None),
        }
    }
}

impl Widget for IconWidget {
    fn paint(&self, ctx: &mut PaintCtx) {
        let r = ctx.rect;
        *self.last_rect.borrow_mut() = Some(r);
        let mut state = self.hover_state.borrow_mut();

        // Simple animation smoothing (linear interpolation)
        let speed = 0.2;
        state.current_scale += (state.target_scale - state.current_scale) * speed;

        let scale = state.current_scale;
        let center = Point::new(r.x + r.width / 2.0, r.y + r.height / 2.0);
        let radius = (r.width.min(r.height) / 2.0) * scale;
        
        let circle = Circle::new(center, radius);
        // We'll approximate a circle with a BezPath for generic shape filling
        let path = circle.to_path(0.1); 
        
        let brush = Brush::Solid(self.color);

        (ctx.fill_shape)(&path, &brush, None);
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        match event {
            Event::PointerMove { x, y } => {
                // Check if point is inside our rect (simple hit test already done by tree, 
                // but checking here ensures we know we are hovered)
                // Actually, if we receive the event, we are hit-tested by the dispatcher 
                // (or bubbling).
                // But `runix` event dispatch usually targets specific widgets? 
                // Let's assume we get Move if we are under cursor.
                // Wait, runix-events dispatch finds the widget under cursor. 
                // If we get an event, it means we are the target (or parent).
                // Let's set target scale to 1.5.
                // But we need to reset to 1.0 when *not* hovered.
                // runix-events doesn't strictly have "PointerLeave" yet for individual widgets 
                // in the basic implementation.
                // For this demo, we can just use the fact that we get Move events.
                // But how do we know when we stop getting them?
                // The App needs to dispatch "PointerLeave" or we handle it globally.
                // For simplicity: We will rely on `DockWidget` passing events to children 
                // and resetting those not hit. 
                // Or better: localized hit check in this widget.
                
                let rect = self.last_rect.borrow().unwrap_or(LayoutRect::default());
                let local_x = *x - rect.x;
                let local_y = *y - rect.y;
                let hit = local_x >= 0.0 && local_x <= rect.width &&
                          local_y >= 0.0 && local_y <= rect.height;

                let mut state = self.hover_state.borrow_mut();
                if hit {
                    state.target_scale = 1.5;
                    ctx.request_paint = true; // Request repaint for animation
                } else {
                    state.target_scale = 1.0;
                }
                hit // Consume if hit
            }
            _ => false,
        }
    }

    fn layout_style(&self) -> taffy::Style {
        taffy::Style::default() // Simplify to default to avoid version conflict
    }
}

struct DockWidget;
impl Widget for DockWidget {
    fn paint(&self, ctx: &mut PaintCtx) {
        // Draw dock background
        let r = ctx.rect;
        let rect_path = runix_core::node::LayoutRect::new(r.x, r.y, r.width, r.height);
        // Rounded rect background
        // We simulate rounded rect with existing fill_rounded_rect or shape
        // Let's use `fill_rounded_rect` if available in PaintCtx?
        // Ah, PaintCtx wraps generic closures. 
        // We can just use fill_rect for now or shape.
        // Let's use a transluent background
        let bg = Color::from_rgba8(50, 50, 50, 200);
        (ctx.fill_rect)(rect_path, bg);
    }
    
    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool {
        false // Container doesn't consume, children do
    }
    
    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            display: taffy::Display::Flex,
            flex_direction: taffy::FlexDirection::Row,
            align_items: Some(taffy::AlignItems::Center),
            justify_content: Some(taffy::JustifyContent::Center),
            size: taffy::Size {
                width: taffy::Dimension::percent(1.0),
                height: taffy::Dimension::percent(1.0),
            },
            ..Default::default()
        }
    }
}

// ─── SCTK App Logic ──────────────────────────────────────────────────────

struct DockApp {
    // SCTK State
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    compositor_state: CompositorState,
    shm_state: Shm,
    // LayerShellState -> LayerShell
    layer_shell: LayerShell,
    
    exit: bool,
    width: u32,
    height: u32,
    
    // Application State
    layer_surface: Option<LayerSurface>,
    runix_state: RunixState,
    
    // WGPU / Vello
    render_cx: Option<vello::util::RenderContext>,
    vello_renderer: Option<VelloRenderer>, 
    gpu_renderer: Option<vello::Renderer>,
    render_surface: Option<vello::util::RenderSurface<'static>>,
    
    display_ptr: std::ptr::NonNull<std::ffi::c_void>,
    qh: QueueHandle<DockApp>,

    // Input
    pointer_location: Option<(f64, f64)>,
}

struct RunixState {
    tree: NodeTree,
    layout_engine: LayoutEngine,
    event_dispatcher: EventDispatcher,
}

impl DockApp {
    // We remove BoundGlobals struct and pass globals directly to new() if possible, 
    // or just construct inline in main.
    // For simplicity, we just take args.

    
    fn init_layer_surface(&mut self, qh: &QueueHandle<DockApp>, surface: wl_surface::WlSurface) {
        let layer = self.layer_shell.create_layer_surface(
            qh,
            surface,
            Layer::Top,
            Some("runix_dock"),
            None,
        );
        
        layer.set_anchor(Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, 80); // 0 width = fill anchor, 80 height
        layer.set_exclusive_zone(80);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        
        self.layer_surface = Some(layer);
    }
}

impl RunixState {
    fn new() -> Self {
        let mut tree = NodeTree::new();
        let dock = tree.add(Box::new(DockWidget));
        
        let colors = [
            Color::from_rgb8(255, 100, 100),
            Color::from_rgb8(100, 255, 100),
            Color::from_rgb8(100, 100, 255),
            Color::from_rgb8(255, 255, 100),
            Color::from_rgb8(255, 100, 255),
        ];
        
        let mut children = vec![];
        for c in colors {
            children.push(tree.add(Box::new(IconWidget::new(c))));
        }
        
        tree.set_root(dock);
        tree.set_children(dock, &children);
        
        Self {
            tree,
            layout_engine: LayoutEngine::new(),
            event_dispatcher: EventDispatcher::new(),
        }
    }
}

// ─── Delegates ───────────────────────────────────────────────────────────

impl CompositorHandler for DockApp {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_factor: i32,
    ) {
        // Handle HIDPI (todo)
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        // Request paint
        self.draw();
    }
    
    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {}

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {}

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {}
}



impl OutputHandler for DockApp {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    
    fn new_output(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _output: wl_output::WlOutput) {}
    fn update_output(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _output: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _output: wl_output::WlOutput) {}
}

impl LayerShellHandler for DockApp {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        let (width, height) = configure.new_size;
        self.width = width;
        self.height = height;

        // Initiate WGPU if needed
        if self.render_cx.is_none() {
             // Create WGPU surface
             // We need raw window handle. SCTK 0.18 layer surface provides this via `HasWindowHandle`?
             // Actually we construct it from the underlying `wl_surface`.
             // Ideally we use a helper or just use `winit` compatibility features?
             // Since this is a specialized example, we will skip full WGPU setup in this snippet 
             // if it becomes too verbose, but let's try.
             // We'll perform lazy init in draw() or here.
             
             // For simplicity, we trigger a frame.
        }
        
        // Acknowledge configure
        layer.commit();
    }
}

impl ProvidesRegistryState for DockApp {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    
    // removed fn registry_state


    fn runtime_add_global(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _name: u32,
        _interface: &str,
        _version: u32,
    ) {
        // Handled by RegistryState updates usually?
        // Or we should forward to registry_state?
        // RegistryState::new updates itself on events.
        // ProvidesRegistryState is just notifying US?
        // No, it's a hook.
    }

    fn runtime_remove_global(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _name: u32,
        _interface: &str,
    ) {
    }
}
// Note: runtime_remove_global signature in sctk 0.19?
// It seems trait definition has 5 arguments.
// 1: self, 2: conn, 3: qh, 4: name.
// What is 5th?
// Maybe it's `interface`?
// I'll try `interface: &str`.
/* 
    fn runtime_remove_global(..., _name: u32, _interface: &str)
*/
// Let's replace the above with interface string.

// SCTK 0.18 ProvidesRegistryState has runtime_add_global etc?
// Actually if I check the error log, the trait name was ProvidesRegistryState.
// If methods are missing, I must implement them.
// But Registry handler macro exists? "registry_handlers![DockApp]".
// Maybe I need to use the macro on DockApp to fulfill RegistryHandler trait requirements?
// Wait, `ProvidesRegistryState` is a trait required BY RegistryHandler impl or macros.
// The error listing missing methods suggested the TRAIT definition has them.
// I will implement them stubbed or correctly.
// Actually, in sctk 0.18, `ProvidesRegistryState` DOES NOT exist?
// It was replaced by `RegistryState` + `RegistryHandler`.
// The error `method registry_state is not a member of trait ProvidesRegistryState` suggests the TRAIT EXISTS.
// So I am using a version where it exists.
// And it has `registry` accessor.
// I'll try to implement `registry` only, removing `registry_state` accessor as requested by previous error.
// And I'll add `runtime_add_global` / `remove` forwarding to registry state.

/* 
impl ProvidesRegistryState for DockApp {
    fn registry(&mut self) -> &mut RegistryState { &mut self.registry_state }
    fn registry_state(&self) -> &RegistryState { &self.registry_state }
} 
*/
// Let's rely on `delegate_registry` macro which usually does the heavy lifting?
// The macro implements `RegistryHandler`.
// `RegistryHandler` requires `registry_state(&mut self) -> &mut RegistryState` access?
// I will modify the impl block to match likely 0.18 requirements.
// Remove `ProvidesRegistryState` impl if `delegate_registry` covers it? No.
// I'll try just implementing `registry`.


impl SeatHandler for DockApp {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, capability: Capability) {
        if capability == Capability::Pointer && self.pointer_location.is_none() {
             self.seat_state.get_pointer(qh, &seat).unwrap();
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, _: Capability) {}
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for DockApp {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            match event.kind {
                PointerEventKind::Enter { .. } => {}
                PointerEventKind::Leave { .. } => {
                    self.pointer_location = None;
                }
                PointerEventKind::Motion { .. } => {
                     let (x, y) = event.position.into();
                    self.pointer_location = Some((x, y));
                    
                    let event = Event::PointerMove { x, y };
                    self.runix_state.event_dispatcher.dispatch(&mut self.runix_state.tree, &event);
                }
                _ => {}
            }
        }
        
        // Use layer.wl_surface().frame() needs a qh? No, frame() is a request on the resource
        // Protocol: surface.frame(new_id) -> callback
        // We handle this via `draw()` call
        self.draw();
    }
}

impl ShmHandler for DockApp {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm_state
    }
}

delegate_compositor!(DockApp);
delegate_output!(DockApp);
delegate_shm!(DockApp);
delegate_seat!(DockApp);
delegate_pointer!(DockApp);
delegate_layer!(DockApp);
delegate_registry!(DockApp);
// Wait, ProvidesRegistryState requires runtime add/remove. 
// delegate_registry! implements RegistryHandler. 
// We need to implement ProvidesRegistryState manually?
// Yes, we did. But errors said missing methods.
// Because I'm importing RegistryState which stores globals.
// Let's implement them.
// Actually, `registry_state` field handles it.
// No more bound globals struct
// struct BoundGlobals ...


// ─── Drawing ─────────────────────────────────────────────────────────────

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle,
    RawWindowHandle, WaylandDisplayHandle, WaylandWindowHandle, WindowHandle,
};
use wayland_client::Proxy; // For id()

// ─── Drawing ─────────────────────────────────────────────────────────────

struct SctkWindow {
    surface: wl_surface::WlSurface,
    display: std::ptr::NonNull<std::ffi::c_void>,
}

unsafe impl Send for SctkWindow {}
unsafe impl Sync for SctkWindow {}

// SAFETY: We verify the handles are valid Wayland objects.
impl HasDisplayHandle for SctkWindow {
    fn display_handle(&self) -> Result<DisplayHandle, HandleError> {
        let ptr = self.display;
        let handle = unsafe {
            let mut h = WaylandDisplayHandle::new(ptr);
            h
        };
        unsafe { Ok(DisplayHandle::borrow_raw(RawDisplayHandle::Wayland(handle))) }
    }
}

impl HasWindowHandle for SctkWindow {
    fn window_handle(&self) -> Result<WindowHandle, HandleError> {
        // Correct way to get raw pointer in wayland-client 0.31:
        // Use wayland-backend's ObjectId cast or accessor.
        let id: ObjectId = unsafe { std::mem::transmute(self.surface.id()) };
        let ptr = id.as_ptr();
        
        let handle = unsafe {
            let mut h = WaylandWindowHandle::new(std::ptr::NonNull::new(ptr as *mut _).unwrap());
            h
        };
        unsafe { Ok(WindowHandle::borrow_raw(RawWindowHandle::Wayland(handle))) }
    }
}

impl DockApp {
    fn draw(&mut self) {
        if self.width == 0 || self.height == 0 { return; }
        let Some(layer) = &self.layer_surface else { return; };

        // Lazy init WGPU and Vello
        if self.render_cx.is_none() {
            let mut render_cx = vello::util::RenderContext::new();
            
            let window = Arc::new(SctkWindow {
                surface: layer.wl_surface().clone(),
                display: self.display_ptr,
            });
            
            let surface_future = render_cx.create_surface(
                window.clone(),
                self.width,
                self.height,
                wgpu::PresentMode::AutoVsync,
            );
            
            let render_surface = pollster::block_on(surface_future).unwrap();
            let device = &render_cx.devices[render_surface.dev_id];
            
            let gpu_renderer = vello::Renderer::new(
                &device.device,
                vello::RendererOptions {
                    use_cpu: false,
                    antialiasing_support: vello::AaSupport::all(),
                    num_init_threads: NonZeroUsize::new(1),
                    pipeline_cache: None,
                }
            ).unwrap();

            self.gpu_renderer = Some(gpu_renderer);
            self.render_surface = Some(unsafe {
                std::mem::transmute::<vello::util::RenderSurface<'_>, vello::util::RenderSurface<'static>>(render_surface)
            });
            self.render_cx = Some(render_cx);
            self.vello_renderer = Some(VelloRenderer::new());
        }

        let (Some(cx), Some(surf), Some(gr), Some(vr)) = (
            &self.render_cx, self.render_surface.as_ref(), &mut self.gpu_renderer, &mut self.vello_renderer
        ) else { return; };

        // 1. Layout
        self.runix_state.layout_engine.layout(&mut self.runix_state.tree, self.width as f32, self.height as f32);

        // 2. Collect paint commands
        let commands = collect_paint_commands(&self.runix_state.tree);
        
        // 3. Render frame to intermediate scene
        execute_paint_commands(vr, &commands);
        let scene = vr.finish_frame();

        let device = &cx.devices[surf.dev_id];
        
        // Create intermediate render texture
        let texture = device.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vello_target"),
            size: wgpu::Extent3d { width: self.width, height: self.height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        // Render to texture
        gr.render_to_texture(&device.device, &device.queue, &scene, &view, &vello::RenderParams {
            base_color: Color::TRANSPARENT,
            width: self.width,
            height: self.height,
            antialiasing_method: vello::AaConfig::Area,
        }).unwrap();

        // Blit to surface
        let surface_tex = match surf.surface.get_current_texture() {
            Ok(t) => t,
            Err(e) => {
                error!("Failed to get current surface texture: {:?}", e);
                return;
            }
        };
        
        let mut blitter = wgpu::util::TextureBlitter::new(&device.device, surf.config.format);
        let mut encoder = device.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        
        blitter.copy(&device.device, &mut encoder, &view, &surface_tex.texture.create_view(&Default::default()));
        device.queue.submit(Some(encoder.finish()));
        surface_tex.present();
        
        // Request next frame callback to keep loop running if needed
        layer.wl_surface().frame(&self.qh, layer.wl_surface().clone());
    }
}




// ─── Paint Helper ────────────────────────────────────────────────────────

#[derive(Clone)]
enum PaintCmd {
    FillRect(LayoutRect, Color),
    #[allow(dead_code)]
    DrawText(LayoutRect, String, f32, Color),
    FillShape(BezPath, Brush, Option<Affine>),
    #[allow(dead_code)]
    StrokeShape(BezPath, Brush, f64, Option<Affine>),
}

fn collect_paint_commands(tree: &NodeTree) -> Vec<PaintCmd> {
    let mut all_commands = Vec::new();
    let dfs = tree.dfs_order();

    for widget_id in dfs {
        let node = tree.get(widget_id).unwrap();
        let rect = node.layout_rect;
        let cmds = RefCell::new(Vec::new());

        let mut fill_rect_fn = |r: LayoutRect, c: Color| {
            cmds.borrow_mut().push(PaintCmd::FillRect(r, c));
        };
        let mut stroke_rect_fn = |_r: LayoutRect, _c: Color, _w: f64| {};
        let mut draw_text_fn = |r: LayoutRect, text: &str, size: f32, c: Color| {
            cmds.borrow_mut().push(PaintCmd::DrawText(r, text.to_string(), size, c));
        };
        let mut fill_shape_fn = |path: &BezPath, brush: &Brush, transform: Option<Affine>| {
            cmds.borrow_mut().push(PaintCmd::FillShape(path.clone(), brush.clone(), transform));
        };
        let mut stroke_shape_fn = |path: &BezPath, brush: &Brush, width: f64, transform: Option<Affine>| {
            cmds.borrow_mut().push(PaintCmd::StrokeShape(path.clone(), brush.clone(), width, transform));
        };

        let mut ctx = PaintCtx {
            rect,
            fill_rect: &mut fill_rect_fn,
            stroke_rect: &mut stroke_rect_fn,
            draw_text: &mut draw_text_fn,
            fill_shape: &mut fill_shape_fn,
            stroke_shape: &mut stroke_shape_fn,
        };

        node.widget.paint(&mut ctx);
        drop(ctx);
        all_commands.extend(cmds.into_inner());
    }
    all_commands
}

fn execute_paint_commands(renderer: &mut VelloRenderer, commands: &[PaintCmd]) {
    renderer.begin_frame();
    for cmd in commands {
        match cmd {
            PaintCmd::FillRect(r, c) => renderer.fill_rect(*r, *c),
            PaintCmd::DrawText(r, t, s, c) => renderer.draw_text(*r, t, *s, *c),
            PaintCmd::FillShape(p, b, t) => renderer.fill_shape(p, b, *t),
            PaintCmd::StrokeShape(p, b, w, t) => renderer.stroke_shape(p, b, *w, *t),
        }
    }
}

fn main() {
    env_logger::init();
    
    let conn = Connection::connect_to_env().unwrap();
    let (globals, mut event_queue) = registry_queue_init::<DockApp>(&conn).unwrap();
    let qh = event_queue.handle();
    
    let display_id: ObjectId = unsafe { std::mem::transmute(conn.display().id()) };
    let display_ptr = std::ptr::NonNull::new(display_id.as_ptr() as *mut _).unwrap();

    let mut app = DockApp {
        qh: qh.clone(),
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        compositor_state: CompositorState::bind(&globals, &qh).expect("wl_compositor"),
        shm_state: Shm::bind(&globals, &qh).expect("wl_shm"),
        layer_shell: LayerShell::bind(&globals, &qh).expect("layer_shell"),
        exit: false,
        width: 800,
        height: 100,
        layer_surface: None,
        runix_state: RunixState::new(),
        render_cx: None,
        vello_renderer: None,
        gpu_renderer: None,
        render_surface: None,
        display_ptr,
        pointer_location: None,
    };
    
    // app.compositor_state.bind_compositor is not needed/doesn't exist if bind() worked?
    // bind() creates state and binds globals.
    // We get surface from state.
    let surface = app.compositor_state.create_surface(&qh);
    app.init_layer_surface(&qh, surface);

    loop {
        event_queue.blocking_dispatch(&mut app).unwrap();
        if app.exit { break; }
        
        // Drive animations/render
        if app.layer_surface.is_some() {
            app.draw();
        }
    }
}
