//! # Runix Render
//!
//! Renderer abstraction trait and **Vello** backend for the Runix UI Framework.
//! Also provides Parley-based text shaping and rendering.

mod text;
mod vello_renderer;

pub use text::TextRenderer;
pub use vello_renderer::VelloRenderer;

use runix_core::LayoutRect;

/// Renderer-agnostic rendering trait.
///
/// Implementors translate abstract drawing commands into backend-specific
/// scene fragments (Vello, software rasterizer, etc.)
pub trait Renderer {
    /// Begin a new frame (clear / reset internal state).
    fn begin_frame(&mut self);

    /// Fill a rectangle with a solid color.
    fn fill_rect(&mut self, rect: LayoutRect, color: peniko::Color);

    /// Fill a rectangle with rounded corners.
    fn fill_rounded_rect(&mut self, rect: LayoutRect, radius: f64, color: peniko::Color);

    /// Stroke a rectangle outline.
    fn stroke_rect(&mut self, rect: LayoutRect, color: peniko::Color, width: f64);

    /// Draw a text string within the given bounding rect.
    fn draw_text(
        &mut self,
        rect: LayoutRect,
        text: &str,
        font_size: f32,
        color: peniko::Color,
    );

    /// Fill a complex shape (path) with a brush (solid color, gradient, image).
    fn fill_shape(
        &mut self,
        path: &kurbo::BezPath,
        brush: &peniko::Brush,
        transform: Option<kurbo::Affine>,
    );

    /// Stroke a complex shape (path) with a brush.
    fn stroke_shape(
        &mut self,
        path: &kurbo::BezPath,
        brush: &peniko::Brush,
        width: f64,
        transform: Option<kurbo::Affine>,
    );

    /// Finish the frame and produce a `vello::Scene`.
    ///
    /// Note: This returns a Vello scene for now. A truly generic API
    /// would return an opaque type, but since Vello is our primary
    /// backend, this is pragmatic.
    fn finish_frame(&mut self) -> vello::Scene;
}
