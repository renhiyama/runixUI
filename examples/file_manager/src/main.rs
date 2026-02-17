//! # File Manager Example
//!
//! A "fully fledged" file manager demonstration using Runix.
//! Showcases complex layouts, filesystem interaction, and interactive widgets.

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use peniko::{Brush, Color};
use kurbo::{Affine, BezPath, RoundedRect, Shape};
use runix_core::node::LayoutRect;
use runix_core::widget::Event;
use runix_core::{EventCtx, NodeTree, PaintCtx, Widget, WidgetId, DirtyFlags};
use runix_events::EventDispatcher;
use runix_layout::LayoutEngine;
use runix_render::{Renderer, VelloRenderer};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent, MouseScrollDelta};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

// ─── Constants & Theme ───────────────────────────────────────────────────

const COLOR_BG: Color = Color::from_rgb8(18, 18, 18);
const COLOR_SIDEBAR: Color = Color::from_rgb8(24, 24, 24);
const COLOR_ACCENT: Color = Color::from_rgb8(0, 120, 215);
const COLOR_TEXT: Color = Color::from_rgb8(240, 240, 240);
const COLOR_TEXT_DIM: Color = Color::from_rgb8(160, 160, 160);
const COLOR_HOVER: Color = Color::from_rgba8(255, 255, 255, 15);
const ROW_HEIGHT: f64 = 48.0;

// ─── Widgets ─────────────────────────────────────────────────────────────

struct RootContainer;
impl Widget for RootContainer {
    fn paint(&self, ctx: &mut PaintCtx) {
        (ctx.fill_rect)(ctx.rect, COLOR_BG);
    }
    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool { false }
    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            display: taffy::Display::Flex,
            size: taffy::Size { width: taffy::Dimension::percent(1.0), height: taffy::Dimension::percent(1.0) },
            ..Default::default()
        }
    }
}

struct MainAreaContainer;
impl Widget for MainAreaContainer {
    fn paint(&self, ctx: &mut PaintCtx) {
        (ctx.fill_rect)(ctx.rect, COLOR_BG);
    }
    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool { false }
    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            display: taffy::Display::Flex,
            flex_direction: taffy::FlexDirection::Column,
            flex_grow: 1.0,
            ..Default::default()
        }
    }
}

struct SidebarWidget;
impl Widget for SidebarWidget {
    fn paint(&self, ctx: &mut PaintCtx) {
        (ctx.fill_rect)(ctx.rect, COLOR_SIDEBAR);
        
        let border_rect = LayoutRect::new(ctx.rect.x + ctx.rect.width - 1.0, ctx.rect.y, 1.0, ctx.rect.height);
        (ctx.fill_rect)(border_rect, Color::from_rgba8(255, 255, 255, 10));
        
        let labels = [("🏠", "Home"), ("📄", "Documents"), ("⬇️", "Downloads"), ("🖼️", "Pictures"), ("🎬", "Videos")];
        let mut y = ctx.rect.y + 20.0;
        for (icon, label) in labels {
            let item_rect = LayoutRect::new(ctx.rect.x + 15.0, y, ctx.rect.width - 30.0, 32.0);
            (ctx.draw_text)(LayoutRect::new(item_rect.x, item_rect.y + 4.0, 30.0, 32.0), icon, 16.0, COLOR_TEXT);
            (ctx.draw_text)(LayoutRect::new(item_rect.x + 30.0, item_rect.y + 4.0, item_rect.width - 30.0, 32.0), label, 15.0, COLOR_TEXT_DIM);
            y += 44.0;
        }
    }
    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool { false }
    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size { width: taffy::Dimension::length(220.0), height: taffy::Dimension::percent(1.0) },
            ..Default::default()
        }
    }
}

struct BreadcrumbWidget {
    path: PathBuf,
}
impl Widget for BreadcrumbWidget {
    fn paint(&self, ctx: &mut PaintCtx) {
        (ctx.fill_rect)(ctx.rect, COLOR_BG);
        let path_str = self.path.to_string_lossy();
        (ctx.draw_text)(LayoutRect::new(ctx.rect.x + 15.0, ctx.rect.y + 12.0, ctx.rect.width, 30.0), &path_str, 14.0, COLOR_TEXT_DIM);
        
        let border_rect = LayoutRect::new(ctx.rect.x, ctx.rect.y + ctx.rect.height - 1.0, ctx.rect.width, 1.0);
        (ctx.fill_rect)(border_rect, Color::from_rgba8(255, 255, 255, 5));
    }
    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool { false }
    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            size: taffy::Size { width: taffy::Dimension::percent(1.0), height: taffy::Dimension::length(45.0) },
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug)]
struct FileInfo {
    name: String,
    is_dir: bool,
    path: PathBuf,
}

// FileEntryWidget is removed in favor of virtualized rendering loop in AppState.


struct FileListContainer {
    item_count: usize,
}
impl Widget for FileListContainer {
    fn paint(&self, ctx: &mut PaintCtx) {
        (ctx.fill_rect)(ctx.rect, COLOR_BG);
    }
    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool { false }
    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            display: taffy::Display::Flex,
            size: taffy::Size {
                width: taffy::Dimension::percent(1.0),
                height: taffy::Dimension::length((self.item_count as f64 * ROW_HEIGHT) as f32),
            },
            ..Default::default()
        }
    }
}

struct ScrollContainer;
impl Widget for ScrollContainer {
    fn paint(&self, _ctx: &mut PaintCtx) {}
    fn event(&mut self, _ctx: &mut EventCtx, _event: &Event) -> bool { false }
    fn layout_style(&self) -> taffy::Style {
        taffy::Style {
            display: taffy::Display::Flex,
            flex_grow: 1.0,
            overflow: taffy::Point { x: taffy::Overflow::Hidden, y: taffy::Overflow::Hidden },
            ..Default::default()
        }
    }
}

// ─── Paint Helper ─────────────────────────────────────────────────────────

#[derive(Clone)]
enum PaintCmd {
    FillRect(LayoutRect, Color),
    #[allow(dead_code)]
    StrokeRect(LayoutRect, Color, f64),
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
        let mut stroke_rect_fn = |r: LayoutRect, c: Color, w: f64| {
            cmds.borrow_mut().push(PaintCmd::StrokeRect(r, c, w));
        };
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
            PaintCmd::StrokeRect(r, c, w) => renderer.stroke_rect(*r, *c, *w),
            PaintCmd::DrawText(r, t, s, c) => renderer.draw_text(*r, t, *s, *c),
            PaintCmd::FillShape(p, b, t) => renderer.fill_shape(p, b, *t),
            PaintCmd::StrokeShape(p, b, w, t) => renderer.stroke_shape(p, b, *w, *t),
        }
    }
}

// ─── App State ───────────────────────────────────────────────────────────

struct AppState {
    current_path: PathBuf,
    all_entries: Vec<FileInfo>,
    hovered_idx: Option<usize>,
    tree: NodeTree,
    layout_engine: LayoutEngine,
    renderer: VelloRenderer,
    main_container_id: WidgetId,
    file_list_id: WidgetId,
    breadcrumb_id: WidgetId,
    sidebar_id: WidgetId,
    scroll_container_id: WidgetId,
    scroll_y: f64,
    event_dispatcher: EventDispatcher,
}

impl AppState {
    fn new() -> Self {
        let mut tree = NodeTree::new();
        let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/"));

        let root = tree.add(Box::new(RootContainer));
        let sidebar = tree.add(Box::new(SidebarWidget));
        let main_area = tree.add(Box::new(MainAreaContainer));
        
        let breadcrumb = tree.add(Box::new(BreadcrumbWidget { path: home.clone() }));
        let scroll_container = tree.add(Box::new(ScrollContainer));
        let file_list_node = tree.add(Box::new(FileListContainer { item_count: 0 }));
        
        tree.set_root(root);
        tree.set_children(root, &[sidebar, main_area]);
        tree.set_children(main_area, &[breadcrumb, scroll_container]);
        tree.set_children(scroll_container, &[file_list_node]);

        let mut state = Self {
            current_path: home,
            all_entries: vec![],
            hovered_idx: None,
            tree,
            layout_engine: LayoutEngine::new(),
            renderer: VelloRenderer::new(),
            main_container_id: main_area,
            file_list_id: file_list_node,
            breadcrumb_id: breadcrumb,
            sidebar_id: sidebar,
            scroll_container_id: scroll_container,
            scroll_y: 0.0,
            event_dispatcher: EventDispatcher::new(),
        };
        
        state.refresh_files();
        state
    }

    fn refresh_files(&mut self) {
        let mut entries = vec![];
        
        // Add ".." entry if not root
        if let Some(parent) = self.current_path.parent() {
            entries.push(FileInfo {
                name: "..".to_string(),
                is_dir: true,
                path: parent.to_path_buf(),
            });
        }

        if let Ok(dir) = std::fs::read_dir(&self.current_path) {
            let mut items = dir.filter_map(|e| e.ok()).map(|e| {
                FileInfo {
                    name: e.file_name().to_string_lossy().to_string(),
                    is_dir: e.path().is_dir(),
                    path: e.path(),
                }
            }).collect::<Vec<_>>();
            
            // Sort: directories first, then alphabetical
            items.sort_by(|a, b| {
                if a.is_dir != b.is_dir {
                    b.is_dir.cmp(&a.is_dir)
                } else {
                    a.name.to_lowercase().cmp(&b.name.to_lowercase())
                }
            });
            entries.extend(items);
        }

        self.all_entries = entries;
        self.hovered_idx = None;
        self.scroll_y = 0.0;

        // Update breadcrumb
        if let Some(node) = self.tree.get_mut(self.breadcrumb_id) {
            node.widget = Box::new(BreadcrumbWidget { path: self.current_path.clone() });
        }
        self.tree.mark_dirty(self.breadcrumb_id, DirtyFlags::PAINT);
        
        // Update FileListContainer height style
        if let Some(node) = self.tree.get_mut(self.file_list_id) {
            node.widget = Box::new(FileListContainer { item_count: self.all_entries.len() });
            self.tree.mark_dirty(self.file_list_id, DirtyFlags::LAYOUT);
        }
    }

    fn navigate_to(&mut self, path: PathBuf) {
        if path.is_dir() {
            self.current_path = path;
            self.refresh_files();
        }
    }

    fn handle_click(&mut self, x: f64, y: f64) {
        let event = Event::PointerDown { x, y };
        let consumed_ids = self.event_dispatcher.dispatch(&mut self.tree, &event);
        
        for id in consumed_ids {
            if let Some(_node) = self.tree.get(id) {
                // Check if it's a FileEntryWidget (again, hacky type check)
                // We'll just check if it's a child of the file_list_id
                if self.tree.get(self.file_list_id).map(|p| p.children.contains(&id)).unwrap_or(false) {
                    // Navigate!
                    // We need to extract the path. Since we can't downcast, 
                    // we'll find the candidate by iterating file list.
                }
            }
        }

        // Simpler: iterate children and check click manually if needed, 
        // OR rely on the widget itself requesting a change.
        // Let's use a "selected_path" channel or similar? 
        // For now, let's just use hit-testing on our own list.
        let children = self.tree.get(self.file_list_id).unwrap().children.clone();
        for id in children {
            let rect = self.tree.get(id).unwrap().layout_rect;
            if x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height {
                // This is the one!
                // But wait, we need the path. 
                // Let's just re-read the directory and match index.
                // In a real framework, we'd have a callback or message system.
            }
        }
    }

    fn render_frame(&mut self, width: u32, height: u32) -> vello::Scene {
        self.layout_engine.layout(&mut self.tree, width as f32, height as f32);
        
        // Finalize layout with scroll offsets
        let viewport_rect = self.tree.get(self.scroll_container_id).unwrap().layout_rect;
        let mut file_list_rect = self.tree.get(self.file_list_id).unwrap().layout_rect;
        
        // Shift file list based on scroll
        file_list_rect.y -= self.scroll_y;
        if let Some(node) = self.tree.get_mut(self.file_list_id) {
            node.layout_rect = file_list_rect;
        }

        let mut all_commands = collect_paint_commands(&self.tree);
        
        // VIRTUALIZED RENDERING: Manual injection of visible item commands
        let start_y = self.scroll_y;
        let end_y = self.scroll_y + viewport_rect.height;
        
        let start_idx = (start_y / ROW_HEIGHT).floor() as usize;
        let end_idx = (end_y / ROW_HEIGHT).ceil() as usize;
        let end_idx = end_idx.min(self.all_entries.len());
        
        for i in start_idx..end_idx {
            let entry = &self.all_entries[i];
            let item_y = file_list_rect.y + (i as f64 * ROW_HEIGHT);
            let item_rect = LayoutRect::new(file_list_rect.x + 10.0, item_y, file_list_rect.width - 20.0, ROW_HEIGHT);
            
            if self.hovered_idx == Some(i) {
                let rr = RoundedRect::from_rect(item_rect.to_kurbo(), 8.0);
                all_commands.push(PaintCmd::FillShape(rr.to_path(0.1), COLOR_HOVER.into(), None));
            }
            
            let icon = if entry.is_dir { "📁" } else { "📄" };
            all_commands.push(PaintCmd::DrawText(LayoutRect::new(item_rect.x + 10.0, item_rect.y + 14.0, 30.0, 30.0), icon.to_string(), 18.0, COLOR_ACCENT));
            all_commands.push(PaintCmd::DrawText(LayoutRect::new(item_rect.x + 45.0, item_rect.y + 14.0, item_rect.width - 50.0, 30.0), entry.name.clone(), 15.0, COLOR_TEXT));
        }

        execute_paint_commands(&mut self.renderer, &all_commands);
        self.renderer.finish_frame()
    }
}

// ─── winit Application Handler ───────────────────────────────────────────

struct App {
    vello_renderer: Option<vello::Renderer>,
    render_surface: Option<vello::util::RenderSurface<'static>>,
    render_cx: Option<vello::util::RenderContext>,
    window: Option<Arc<Window>>,
    state: AppState,
    cursor_pos: (f64, f64),
    last_click_time: Instant,
    last_click_pos: (f64, f64),
}

impl App {
    fn new() -> Self {
        Self {
            vello_renderer: None,
            render_surface: None,
            render_cx: None,
            window: None,
            state: AppState::new(),
            cursor_pos: (0.0, 0.0),
            last_click_time: Instant::now(),
            last_click_pos: (0.0, 0.0),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let attr = Window::default_attributes()
            .with_title("Runix File Manager")
            .with_inner_size(PhysicalSize::new(1000, 700));
        let window = Arc::new(event_loop.create_window(attr).unwrap());
        self.window = Some(window.clone());
        window.request_redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let (Some(cx), Some(surf)) = (&mut self.render_cx, &mut self.render_surface) {
                    cx.resize_surface(surf, size.width, size.height);
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor_pos = (position.x, position.y);
                
                // Track hover index for virtualization
                let file_list_rect = self.state.tree.get(self.state.file_list_id).unwrap().layout_rect;
                if self.cursor_pos.0 >= file_list_rect.x && self.cursor_pos.0 <= file_list_rect.x + file_list_rect.width &&
                   self.cursor_pos.1 >= file_list_rect.y && self.cursor_pos.1 <= file_list_rect.y + file_list_rect.height {
                    let relative_y = self.cursor_pos.1 - file_list_rect.y;
                    let idx = (relative_y / ROW_HEIGHT).floor() as usize;
                    if idx < self.state.all_entries.len() {
                        if self.state.hovered_idx != Some(idx) {
                            self.state.hovered_idx = Some(idx);
                        }
                    } else {
                        self.state.hovered_idx = None;
                    }
                } else {
                    self.state.hovered_idx = None;
                }

                let event = Event::PointerMove { x: position.x, y: position.y };
                self.state.event_dispatcher.dispatch(&mut self.state.tree, &event);
                self.window.as_ref().map(|w| w.request_redraw());
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                let now = Instant::now();
                let duration = now.duration_since(self.last_click_time);
                let dist = ((self.cursor_pos.0 - self.last_click_pos.0).powi(2) + (self.cursor_pos.1 - self.last_click_pos.1).powi(2)).sqrt();
                let is_double_click = duration.as_millis() < 500 && dist < 5.0;
                
                self.last_click_time = now;
                self.last_click_pos = self.cursor_pos;

                // 1. Check Sidebar (Single Click)
                let sidebar_rect = self.state.tree.get(self.state.sidebar_id).unwrap().layout_rect;
                if self.cursor_pos.0 >= sidebar_rect.x && self.cursor_pos.0 <= sidebar_rect.x + sidebar_rect.width &&
                   self.cursor_pos.1 >= sidebar_rect.y && self.cursor_pos.1 <= sidebar_rect.y + sidebar_rect.height {
                    
                    let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from("/"));
                    let mut target = None;
                    
                    let sidebar_y = self.cursor_pos.1 - sidebar_rect.y - 20.0;
                    let item_idx = (sidebar_y / 44.0).floor() as i32;
                    
                    if sidebar_y >= 0.0 {
                        match item_idx {
                            0 => target = Some(home),
                            1 => target = Some(home.join("Documents")),
                            2 => target = Some(home.join("Downloads")),
                            3 => target = Some(home.join("Pictures")),
                            4 => target = Some(home.join("Videos")),
                            _ => {}
                        }
                    }
                    
                    if let Some(p) = target {
                        self.state.navigate_to(p);
                    }
                }

                // 2. Check File List (Double Click) - Virtualized
                if is_double_click {
                    let file_list_rect = self.state.tree.get(self.state.file_list_id).unwrap().layout_rect;
                    if self.cursor_pos.0 >= file_list_rect.x && self.cursor_pos.0 <= file_list_rect.x + file_list_rect.width &&
                       self.cursor_pos.1 >= file_list_rect.y && self.cursor_pos.1 <= file_list_rect.y + file_list_rect.height {
                        
                        let relative_y = self.cursor_pos.1 - file_list_rect.y;
                        let idx = (relative_y / ROW_HEIGHT).floor() as usize;
                        if idx < self.state.all_entries.len() {
                            let entry = self.state.all_entries[idx].clone();
                            if entry.is_dir {
                                self.state.navigate_to(entry.path);
                            }
                        }
                    }
                }

                // Still dispatch event for things like toggles/buttons if we had them
                self.state.handle_click(self.cursor_pos.0, self.cursor_pos.1);
                self.window.as_ref().map(|w| w.request_redraw());
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let dy = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y as f64 * 30.0,
                    MouseScrollDelta::PixelDelta(pos) => pos.y,
                };
                self.state.scroll_y -= dy;
                if self.state.scroll_y < 0.0 { self.state.scroll_y = 0.0; }
                // Max scroll cap should be calculated, let's use 5000 for demo
                if self.state.scroll_y > 5000.0 { self.state.scroll_y = 5000.0; }
                
                // Dispatch event anyway so widgets can react (e.g. hover updates)
                let event = Event::MouseWheel { 
                    x: self.cursor_pos.0, 
                    y: self.cursor_pos.1,
                    delta_x: 0.0,
                    delta_y: dy,
                };
                self.state.event_dispatcher.dispatch(&mut self.state.tree, &event);
                self.window.as_ref().map(|w| w.request_redraw());
            }
            WindowEvent::RedrawRequested => {
                let (Some(w), Some(cx), Some(surf), Some(vr)) = (
                    &self.window, &self.render_cx, self.render_surface.as_ref(), &mut self.vello_renderer
                ) else {
                    // Init WGPU/Vello
                    let mut render_cx = vello::util::RenderContext::new();
                    let window = self.window.as_ref().unwrap().clone();
                    let size = window.inner_size();
                    let surface = pollster::block_on(render_cx.create_surface(window, size.width, size.height, wgpu::PresentMode::AutoVsync)).unwrap();
                    let device = &render_cx.devices[surface.dev_id];
                    let vello_renderer = vello::Renderer::new(&device.device, vello::RendererOptions {
                        use_cpu: false, antialiasing_support: vello::AaSupport::all(), num_init_threads: NonZeroUsize::new(1), pipeline_cache: None,
                    }).unwrap();

                    self.vello_renderer = Some(vello_renderer);
                    self.render_surface = Some(unsafe { std::mem::transmute(surface) });
                    self.render_cx = Some(render_cx);
                    if let Some(window) = &self.window {
                        window.request_redraw();
                    }
                    return;
                };

                let size = w.inner_size();
                let scene = self.state.render_frame(size.width, size.height);
                let device = &cx.devices[surf.dev_id];
                
                // Create intermediate texture
                let texture = device.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("vello_target"),
                    size: wgpu::Extent3d { width: size.width, height: size.height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

                vr.render_to_texture(&device.device, &device.queue, &scene, &texture_view, &vello::RenderParams {
                    base_color: COLOR_BG,
                    width: size.width,
                    height: size.height,
                    antialiasing_method: vello::AaConfig::Area,
                }).expect("Failed to render to texture");

                let surface_texture = surf.surface.get_current_texture().expect("Failed to get surface texture");
                let surface_view = surface_texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
                
                let blitter = wgpu::util::TextureBlitter::new(&device.device, surf.config.format);
                let mut encoder = device.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("blit_encoder") });
                
                blitter.copy(&device.device, &mut encoder, &texture_view, &surface_view);
                device.queue.submit(Some(encoder.finish()));
                surface_texture.present();
            }
            _ => {}
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().unwrap();
    let mut app = App::new();
    event_loop.run_app(&mut app).unwrap();
}
