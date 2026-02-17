use parley::{FontContext, LayoutContext};

/// Handles text shaping and layout via **Parley**.
///
/// Holds the `FontContext` (font database) and `LayoutContext` (scratch memory),
/// both intended to be long-lived (one per application).
pub struct TextRenderer {
    pub font_cx: FontContext,
    pub layout_cx: LayoutContext,
}

impl TextRenderer {
    pub fn new() -> Self {
        Self {
            font_cx: FontContext::new(),
            layout_cx: LayoutContext::new(),
        }
    }

    /// Shape and lay out a single paragraph of text.
    ///
    /// Returns a Parley `Layout<[u8; 4]>` — the brush type is a 4-byte RGBA
    /// color that Parley uses internally. We convert `peniko::Color` to `[u8; 4]`
    /// before passing to the builder.
    pub fn layout_text(
        &mut self,
        text: &str,
        font_size: f32,
        color_rgba: [u8; 4],
        max_width: Option<f32>,
        display_scale: f32,
    ) -> parley::Layout<[u8; 4]> {
        let mut builder = self.layout_cx.ranged_builder(
            &mut self.font_cx,
            text,
            display_scale,
            true, // enable_bidi
        );

        builder.push_default(parley::StyleProperty::FontSize(font_size));
        builder.push_default(parley::StyleProperty::Brush(color_rgba));

        let mut layout = builder.build(text);
        layout.break_all_lines(max_width);
        layout.align(
            max_width,
            parley::Alignment::Start,
            parley::AlignmentOptions::default(),
        );

        layout
    }
}

impl Default for TextRenderer {
    fn default() -> Self {
        Self::new()
    }
}
