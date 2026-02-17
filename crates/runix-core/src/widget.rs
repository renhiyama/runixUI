use crate::context::{EventCtx, PaintCtx};

/// An event produced by the input subsystem.
#[derive(Debug, Clone)]
pub enum Event {
    PointerDown { x: f64, y: f64 },
    PointerUp { x: f64, y: f64 },
    PointerMove { x: f64, y: f64 },
    PointerLeave,
    MouseWheel { x: f64, y: f64, delta_x: f64, delta_y: f64 },
}

/// The core widget trait.
///
/// Every UI element implements this trait. It is object-safe so that
/// widgets can be stored as `Box<dyn Widget>` in the node tree.
pub trait Widget {
    /// Paint this widget using the provided rendering context.
    fn paint(&self, ctx: &mut PaintCtx);

    /// Handle an input event. Return `true` if the event was consumed.
    fn event(&mut self, ctx: &mut EventCtx, event: &Event) -> bool;

    /// Return the Taffy layout style for this widget.
    fn layout_style(&self) -> taffy::Style;

    /// Optional: provide text content for measurement purposes.
    /// Leaf text nodes should return `Some(text)`.
    fn text_content(&self) -> Option<&str> {
        None
    }

    /// Optional: provide a desired font size for text measurement.
    fn font_size(&self) -> f32 {
        16.0
    }
}
