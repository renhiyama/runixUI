//! # Rotating Triangle Example
//!
//! Demonstrates GPU-accelerated animation by rotating a gradient triangle.

use std::cell::RefCell;
use std::f64::consts::PI;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Instant;

use peniko::{Brush, Color, Gradient};
use kurbo::{Affine, BezPath};
use runix_core::node::LayoutRect;
use runix_core::widget::Event;
use runix_core::{DirtyFlags, EventCtx, NodeTree, PaintCtx, Widget, WidgetId};
use runix_layout::LayoutEngine;
use runix_render::{Renderer, VelloRenderer};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

// ─── Widgets ─────────────────────────────────────────────────────────────

struct RotatingTriangleWidget {
    angle: f64,
}

impl Widget for RotatingTriangleWidget {
    fn paint(&self, ctx: &mut PaintCtx) {
        let r = ctx.rect;
        
        // Define a triangle path
        let mut path = BezPath::new();
        path.move_to((r.x + r.width / 2.0, r.y));
        path.line_to((r.x + r.width, r.y + r.height));
        path.line_to((r.x, r.y + r.height));
        path.close_path();

        // Create a gradient
        let gradient = Gradient::new_linear(
            (r.x, r.y),
            (r.x, r.y + r.height)
        ).with_stops([
            (0.0, Color::from_rgb8(255, 100, 50)),
            (0.5, Color::from_rgb8(100, 50, 255)),
            (1.0, Color::from_rgb8(50, 255, 150)),
        ]);
        let brush = Brush::Gradient(gradient);

        // Calculate rotation around the center of the rect
        let center_x = r.x + r.width / 2.0;
        let center_y = r.y + r.height / 2.0;
        
        // Transform: Move to origin -> Rotate -> Move back
        let transform = Affine::translate((center_x, center_y))
            * Affine::rotate(self.angle)
            * Affine::translate((-center_x, -center_y));

        (ctx.fill_shape)(&path, &brush, Some(transform));
    }

    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool {
        false
    }

    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size {
                width: taffy::Dimension::percent(0.8),
                height: taffy::Dimension::percent(0.8),
            },
            margin: taffy::Rect::auto(), // Center in parent
            ..Default::default()
        }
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

// ─── App State ───────────────────────────────────────────────────────────

struct AppState {
    tree: NodeTree,
    layout_engine: LayoutEngine,
    renderer: VelloRenderer,
    triangle_id: WidgetId,
    start_time: Instant,
}

impl AppState {
    fn new() -> Self {
        let mut tree = NodeTree::new();
        let root = tree.add(Box::new(RotatingTriangleWidget { angle: 0.0 }));
        tree.set_root(root);
        tree.set_children(root, &[]);

        Self {
            tree,
            layout_engine: LayoutEngine::new(),
            renderer: VelloRenderer::new(),
            triangle_id: root,
            start_time: Instant::now(),
        }
    }

    fn update_animation(&mut self) {
        let elapsed = self.start_time.elapsed().as_secs_f64();
        let angle = elapsed * PI / 2.0; // 90 degrees per second

        if let Some(node) = self.tree.get_mut(self.triangle_id) {
            node.widget = Box::new(RotatingTriangleWidget { angle });
            // Mark paint dirty
            node.dirty |= DirtyFlags::PAINT;
        }
    }

    fn render_frame(&mut self, width: u32, height: u32) -> vello::Scene {
        self.layout_engine.layout(&mut self.tree, width as f32, height as f32);
        let commands = collect_paint_commands(&self.tree);
        execute_paint_commands(&mut self.renderer, &commands);
        self.renderer.finish_frame()
    }
}

// ─── Winit Boilerplate ───────────────────────────────────────────────────

struct App {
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
        if self.window.is_some() { return; }
        
        let window = Arc::new(event_loop.create_window(
            Window::default_attributes()
                .with_title("Rotating Triangle")
                .with_inner_size(PhysicalSize::new(600, 600))
        ).unwrap());

        let mut render_cx = vello::util::RenderContext::new();
        let surface_future = render_cx.create_surface(
            window.clone(),
            window.inner_size().width,
            window.inner_size().height,
            wgpu::PresentMode::AutoVsync, // VSync for smooth animation
        );
        let render_surface = pollster::block_on(surface_future).unwrap();
        let device = &render_cx.devices[render_surface.dev_id];
        
        let vello_renderer = vello::Renderer::new(
            &device.device,
            vello::RendererOptions {
                use_cpu: false,
                antialiasing_support: vello::AaSupport::all(),
                num_init_threads: NonZeroUsize::new(1),
                pipeline_cache: None,
            }
        ).unwrap();

        self.window = Some(window);
        self.vello_renderer = Some(vello_renderer);
        self.render_surface = Some(unsafe {
            std::mem::transmute::<vello::util::RenderSurface<'_>, vello::util::RenderSurface<'static>>(render_surface)
        });
        self.render_cx = Some(render_cx);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let (Some(cx), Some(surf)) = (&self.render_cx, self.render_surface.as_mut()) {
                    cx.resize_surface(surf, size.width, size.height);
                }
                self.window.as_ref().map(|w| w.request_redraw());
            }
            WindowEvent::RedrawRequested => {
                let (Some(w), Some(cx), Some(surf), Some(vr)) = (
                    &self.window, &self.render_cx, self.render_surface.as_ref(), &mut self.vello_renderer
                ) else { return; };

                let size = w.inner_size();
                if size.width == 0 || size.height == 0 { return; }

                // Animation step
                self.state.update_animation();

                let scene = self.state.render_frame(size.width, size.height);
                let device = &cx.devices[surf.dev_id];
                
                let texture = device.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("target"),
                    size: wgpu::Extent3d { width: size.width, height: size.height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

                vr.render_to_texture(&device.device, &device.queue, &scene, &view, &vello::RenderParams {
                    base_color: Color::BLACK,
                    width: size.width,
                    height: size.height,
                    antialiasing_method: vello::AaConfig::Area,
                }).unwrap();

                let surface_tex = surf.surface.get_current_texture().unwrap();
                let mut blitter = wgpu::util::TextureBlitter::new(&device.device, surf.config.format);
                let mut encoder = device.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                
                blitter.copy(&device.device, &mut encoder, &view, &surface_tex.texture.create_view(&Default::default()));
                device.queue.submit(Some(encoder.finish()));
                surface_tex.present();

                // Request next frame for continuous animation
                w.request_redraw();
            }
            _ => {}
        }
    }
}

fn main() {
    env_logger::init();
    let event_loop = EventLoop::new().unwrap();
    let mut app = App::new();
    event_loop.run_app(&mut app).unwrap();
}
