use crate::id::WidgetId;
use crate::node::LayoutRect;

/// Rendering context passed to `Widget::paint()`.
///
/// This is renderer-agnostic: the concrete renderer fills delegate
/// closures / trait objects that widgets call through helper methods.
pub struct PaintCtx<'a> {
    /// The layout rect of the widget being painted.
    pub rect: LayoutRect,

    // Closures that delegate to the real Renderer.
    // We use `FnMut` so we can close over a `&mut Renderer`.
    pub fill_rect: &'a mut dyn FnMut(LayoutRect, peniko::Color),
    pub stroke_rect: &'a mut dyn FnMut(LayoutRect, peniko::Color, f64),
    pub draw_text: &'a mut dyn FnMut(LayoutRect, &str, f32, peniko::Color),

    pub fill_shape:
        &'a mut dyn FnMut(&kurbo::BezPath, &peniko::Brush, Option<kurbo::Affine>),
    pub stroke_shape:
        &'a mut dyn FnMut(&kurbo::BezPath, &peniko::Brush, f64, Option<kurbo::Affine>),
}

/// Event context passed to `Widget::event()`.
pub struct EventCtx {
    /// ID of the widget receiving this event.
    pub target: WidgetId,
    /// The layout rect of the widget receiving the event.
    pub rect: LayoutRect,
    /// Set this to `true` to request a repaint.
    pub request_paint: bool,
    /// Set this to `true` to request a layout recomputation.
    pub request_layout: bool,
}

impl EventCtx {
    pub fn new(target: WidgetId, rect: LayoutRect) -> Self {
        Self {
            target,
            rect,
            request_paint: false,
            request_layout: false,
        }
    }
}
