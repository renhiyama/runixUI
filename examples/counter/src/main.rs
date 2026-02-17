//! # Counter Example
//!
//! Demonstrates the full Runix UI pipeline:
//! **Input → State Change → Taffy Layout → Vello Render**

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::sync::Arc;

use peniko::{Brush, Color};
use kurbo::{Affine, BezPath};
use runix_core::node::LayoutRect;
use runix_core::widget::Event;
use runix_core::{EventCtx, NodeTree, PaintCtx, Widget, WidgetId};
use runix_events::EventDispatcher;
use runix_layout::LayoutEngine;
use runix_render::{Renderer, VelloRenderer};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

// ─── Color palette ───────────────────────────────────────────────────────

const BG_COLOR: Color = Color::from_rgb8(26, 26, 46);
const BUTTON_COLOR: Color = Color::from_rgb8(86, 100, 210);
const LABEL_COLOR: Color = Color::from_rgb8(230, 230, 250);
const TEXT_COLOR: Color = Color::from_rgb8(255, 255, 255);

// ─── Widgets ─────────────────────────────────────────────────────────────

struct ContainerWidget;

impl Widget for ContainerWidget {
    fn paint(&self, ctx: &mut PaintCtx) {
        (ctx.fill_rect)(ctx.rect, BG_COLOR);
    }

    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool {
        false
    }

    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            display: taffy::Display::Flex,
            flex_direction: taffy::FlexDirection::Column,
            align_items: Some(taffy::AlignItems::Center),
            justify_content: Some(taffy::JustifyContent::Center),
            size: taffy::Size {
                width: taffy::Dimension::percent(1.0),
                height: taffy::Dimension::percent(1.0),
            },
            gap: taffy::Size {
                width: taffy::LengthPercentage::length(0.0),
                height: taffy::LengthPercentage::length(24.0),
            },
            ..Default::default()
        }
    }
}

struct LabelWidget {
    text: String,
}

impl LabelWidget {
    fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
        }
    }
}

impl Widget for LabelWidget {
    fn paint(&self, ctx: &mut PaintCtx) {
        (ctx.draw_text)(ctx.rect, &self.text, 28.0, LABEL_COLOR);
    }

    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool {
        false
    }

    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(250.0),
                height: taffy::Dimension::length(44.0),
            },
            justify_content: Some(taffy::JustifyContent::Center),
            align_items: Some(taffy::AlignItems::Center),
            ..Default::default()
        }
    }

    fn text_content(&self) -> Option<&str> {
        Some(&self.text)
    }

    fn font_size(&self) -> f32 {
        28.0
    }
}

struct ButtonWidget {
    label: String,
}

impl ButtonWidget {
    fn new(label: &str) -> Self {
        Self {
            label: label.to_string(),
        }
    }
}

impl Widget for ButtonWidget {
    fn paint(&self, ctx: &mut PaintCtx) {
        let r = ctx.rect;
        (ctx.fill_rect)(LayoutRect::new(r.x, r.y, r.width, r.height), BUTTON_COLOR);
        let text_rect = LayoutRect::new(r.x + 16.0, r.y + 10.0, r.width - 32.0, r.height - 20.0);
        (ctx.draw_text)(text_rect, &self.label, 20.0, TEXT_COLOR);
    }

    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool {
        match event {
            Event::PointerDown { .. } => {
                ctx.request_paint = true;
                ctx.request_layout = true;
                true
            }
            _ => false,
        }
    }

    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::length(200.0),
                height: taffy::Dimension::length(50.0),
            },
            justify_content: Some(taffy::JustifyContent::Center),
            align_items: Some(taffy::AlignItems::Center),
            ..Default::default()
        }
    }
}

// ─── Paint helper ────────────────────────────────────────────────────────

/// Paint the widget tree into a VelloRenderer, returning the scene.
/// We use a two-phase approach to avoid borrow conflicts:
///  1. Collect paint commands from all widgets
///  2. Execute them on the renderer
#[derive(Clone)]
enum PaintCmd {
    FillRect(LayoutRect, Color),
    DrawText(LayoutRect, String, f32, Color),
    FillShape(BezPath, Brush, Option<Affine>),
    StrokeShape(BezPath, Brush, f64, Option<Affine>),
}

fn collect_paint_commands(tree: &NodeTree) -> Vec<PaintCmd> {
    let mut all_commands = Vec::new();

    let dfs = tree.dfs_order();
    for widget_id in dfs {
        let node = tree.get(widget_id).unwrap();
        let rect = node.layout_rect;

        // Use RefCell to allow multiple closures to share mutable access
        let cmds = RefCell::new(Vec::<PaintCmd>::new());

        let mut fill_rect_fn = |r: LayoutRect, c: Color| {
            cmds.borrow_mut().push(PaintCmd::FillRect(r, c));
        };
        let mut stroke_rect_fn = |_r: LayoutRect, _c: Color, _w: f64| {};
        let mut draw_text_fn = |r: LayoutRect, text: &str, size: f32, c: Color| {
            cmds.borrow_mut()
                .push(PaintCmd::DrawText(r, text.to_string(), size, c));
        };
        let mut fill_shape_fn = |path: &BezPath, brush: &Brush, transform: Option<Affine>| {
            cmds.borrow_mut().push(PaintCmd::FillShape(
                path.clone(),
                brush.clone(),
                transform,
            ));
        };
        let mut stroke_shape_fn =
            |path: &BezPath, brush: &Brush, width: f64, transform: Option<Affine>| {
                cmds.borrow_mut().push(PaintCmd::StrokeShape(
                    path.clone(),
                    brush.clone(),
                    width,
                    transform,
                ));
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

        // Drop closures before accessing cmds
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
            PaintCmd::DrawText(r, text, size, c) => renderer.draw_text(*r, text, *size, *c),
            PaintCmd::FillShape(path, brush, transform) => {
                renderer.fill_shape(path, brush, *transform)
            }
            PaintCmd::StrokeShape(path, brush, width, transform) => {
                renderer.stroke_shape(path, brush, *width, *transform)
            }
        }
    }
}

// ─── Application State ──────────────────────────────────────────────────

struct AppState {
    counter: i32,
    tree: NodeTree,
    layout_engine: LayoutEngine,
    renderer: VelloRenderer,
    label_id: WidgetId,
    button_id: WidgetId,
    cursor_x: f64,
    cursor_y: f64,
    event_dispatcher: EventDispatcher,
}

impl AppState {
    fn new() -> Self {
        let mut tree = NodeTree::new();

        let root = tree.add(Box::new(ContainerWidget));
        let label = tree.add(Box::new(LabelWidget::new("Count: 0")));
        let button = tree.add(Box::new(ButtonWidget::new("  Increment  ")));

        tree.set_root(root);
        tree.set_children(root, &[label, button]);

        Self {
            counter: 0,
            tree,
            layout_engine: LayoutEngine::new(),
            renderer: VelloRenderer::new(),
            label_id: label,
            button_id: button,
            cursor_x: 0.0,
            cursor_y: 0.0,
            event_dispatcher: EventDispatcher::new(),
        }
    }

    fn handle_click(&mut self) {
        let event = Event::PointerDown {
            x: self.cursor_x,
            y: self.cursor_y,
        };

        let dirty = self.event_dispatcher.dispatch(&mut self.tree, &event);

        if dirty.contains(&self.button_id) {
            self.counter += 1;
            if let Some(node) = self.tree.get_mut(self.label_id) {
                node.widget = Box::new(LabelWidget::new(&format!("Count: {}", self.counter)));
            }
            self.tree
                .mark_dirty(self.label_id, runix_core::DirtyFlags::ALL);
        }
    }

    fn render_frame(&mut self, width: u32, height: u32) -> vello::Scene {
        // 1. Layout
        self.layout_engine
            .layout(&mut self.tree, width as f32, height as f32);

        // 2. Collect paint commands (read-only tree access)
        let commands = collect_paint_commands(&self.tree);

        // 3. Execute paint commands (write to renderer)
        execute_paint_commands(&mut self.renderer, &commands);

        self.renderer.finish_frame()
    }
}

// ─── winit Application Handler ──────────────────────────────────────────

struct App {
    // Fields drop in declaration order value.
    // We must drop the surface and renderer before the window and context.
    vello_renderer: Option<vello::Renderer>,
    render_surface: Option<vello::util::RenderSurface<'static>>,
    render_cx: Option<vello::util::RenderContext>,
    window: Option<Arc<Window>>,
    state: AppState,
}

impl App {
    fn new() -> Self {
        Self {
            vello_renderer: None,
            render_surface: None,
            render_cx: None,
            window: None,
            state: AppState::new(),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let window_attrs = Window::default_attributes()
            .with_title("Runix Counter")
            .with_inner_size(PhysicalSize::new(600u32, 400u32));

        let window = Arc::new(
            event_loop
                .create_window(window_attrs)
                .expect("Failed to create window"),
        );

        let mut render_cx = vello::util::RenderContext::new();

        let surface_future = render_cx.create_surface(
            window.clone(),
            window.inner_size().width,
            window.inner_size().height,
            wgpu::PresentMode::AutoVsync,
        );

        let render_surface =
            pollster::block_on(surface_future).expect("Failed to create render surface");

        let device = &render_cx.devices[render_surface.dev_id];

        let vello_renderer = vello::Renderer::new(
            &device.device,
            vello::RendererOptions {
                use_cpu: false,
                antialiasing_support: vello::AaSupport::all(),
                num_init_threads: NonZeroUsize::new(1),
                pipeline_cache: None,
            },
        )
        .expect("Failed to create vello::Renderer");

        self.window = Some(window);
        self.vello_renderer = Some(vello_renderer);
        // SAFETY: surface references the window which is kept alive in self.window (Arc)
        self.render_surface = Some(unsafe {
            std::mem::transmute::<
                vello::util::RenderSurface<'_>,
                vello::util::RenderSurface<'static>,
            >(render_surface)
        });
        self.render_cx = Some(render_cx);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if let (Some(render_cx), Some(surface)) =
                    (&self.render_cx, self.render_surface.as_mut())
                {
                    render_cx.resize_surface(surface, new_size.width, new_size.height);
                }
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.state.cursor_x = position.x;
                self.state.cursor_y = position.y;
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.state.handle_click();
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                let Some(window) = &self.window else { return };
                let Some(render_cx) = &self.render_cx else {
                    return;
                };
                let Some(surface) = self.render_surface.as_ref() else {
                    return;
                };
                let Some(vello_renderer) = &mut self.vello_renderer else {
                    return;
                };

                let size = window.inner_size();
                if size.width == 0 || size.height == 0 {
                    return;
                }

                let scene = self.state.render_frame(size.width, size.height);

                // Create intermediate render texture
                let device = &render_cx.devices[surface.dev_id];
                let texture = device.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("vello_target"),
                    size: wgpu::Extent3d {
                        width: size.width,
                        height: size.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::STORAGE_BINDING
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });

                let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

                vello_renderer
                    .render_to_texture(
                        &device.device,
                        &device.queue,
                        &scene,
                        &texture_view,
                        &vello::RenderParams {
                            base_color: BG_COLOR,
                            width: size.width,
                            height: size.height,
                            antialiasing_method: vello::AaConfig::Area,
                        },
                    )
                    .expect("Failed to render to texture");

                // Blit from intermediate texture to surface
                let surface_texture = surface
                    .surface
                    .get_current_texture()
                    .expect("Failed to get surface texture");

                let mut blitter = wgpu::util::TextureBlitter::new(
                    &device.device,
                    surface.config.format,
                );

                let mut encoder = device
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("blit_encoder"),
                    });

                let surface_view = surface_texture
                    .texture
                    .create_view(&wgpu::TextureViewDescriptor::default());

                blitter.copy(
                    &device.device,
                    &mut encoder,
                    &texture_view,
                    &surface_view,
                );

                device.queue.submit(Some(encoder.finish()));
                surface_texture.present();
            }
            _ => {}
        }
    }
}

fn main() {
    env_logger::init();

    let event_loop = EventLoop::new().expect("Failed to create event loop");
    let mut app = App::new();
    event_loop.run_app(&mut app).expect("Event loop failed");
}
