use peniko::Color;
use runix_core::LayoutRect;
use vello::Scene;

use crate::text::TextRenderer;
use crate::Renderer;

/// Vello-backed implementation of the `Renderer` trait.
///
/// Translates abstract drawing commands into `vello::Scene` fragments
/// using `kurbo` geometry primitives and `peniko` brushes.
pub struct VelloRenderer {
    scene: Scene,
    text: TextRenderer,
}

impl VelloRenderer {
    pub fn new() -> Self {
        Self {
            scene: Scene::new(),
            text: TextRenderer::new(),
        }
    }
}

impl Default for VelloRenderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Convert a peniko Color to [u8; 4] RGBA for Parley.
fn color_to_rgba(color: Color) -> [u8; 4] {
    // peniko 0.6 Color is AlphaColor<Srgb>. Use to_rgba8().
    let components = color.components;
    let r = (components[0] * 255.0) as u8;
    let g = (components[1] * 255.0) as u8;
    let b = (components[2] * 255.0) as u8;
    let a = (components[3] * 255.0) as u8;
    [r, g, b, a]
}

impl Renderer for VelloRenderer {
    fn begin_frame(&mut self) {
        self.scene.reset();
    }

    fn fill_rect(&mut self, rect: LayoutRect, color: Color) {
        self.scene.fill(
            peniko::Fill::NonZero,
            kurbo::Affine::IDENTITY,
            color,
            None,
            &rect.to_kurbo(),
        );
    }

    fn fill_rounded_rect(&mut self, rect: LayoutRect, radius: f64, color: Color) {
        let krect = rect.to_kurbo();
        let rrect = kurbo::RoundedRect::from_rect(krect, radius);
        self.scene.fill(
            peniko::Fill::NonZero,
            kurbo::Affine::IDENTITY,
            color,
            None,
            &rrect,
        );
    }

    fn stroke_rect(&mut self, rect: LayoutRect, color: Color, width: f64) {
        self.scene.stroke(
            &kurbo::Stroke::new(width),
            kurbo::Affine::IDENTITY,
            color,
            None,
            &rect.to_kurbo(),
        );
    }

    fn draw_text(
        &mut self,
        rect: LayoutRect,
        text: &str,
        font_size: f32,
        color: Color,
    ) {
        let rgba = color_to_rgba(color);
        let layout = self
            .text
            .layout_text(text, font_size, rgba, Some(rect.width as f32), 1.0);

        // Render each glyph run from the Parley layout
        for line in layout.lines() {
            for item in line.items() {
                if let parley::PositionedLayoutItem::GlyphRun(glyph_run) = item {
                    let run = glyph_run.run();
                    let font = run.font();
                    let run_font_size = run.font_size();
                    let synthesis = run.synthesis();
                    let glyph_xform = synthesis
                        .skew()
                        .map(|angle| kurbo::Affine::skew(angle.to_radians().tan() as f64, 0.0));

                    let coords: Vec<vello::NormalizedCoord> = run
                        .normalized_coords()
                        .iter()
                        .copied()
                        .collect();

                    let mut x_offset = glyph_run.offset();
                    let y_offset = glyph_run.baseline();

                    // Collect glyphs first
                    let fill_glyphs: Vec<vello::Glyph> = glyph_run
                        .glyphs()
                        .map(|g| {
                            let gx = x_offset + g.x;
                            let gy = y_offset - g.y;
                            x_offset += g.advance;
                            vello::Glyph {
                                id: g.id as u32,
                                x: gx,
                                y: gy,
                            }
                        })
                        .collect();

                    // Get the brush color from the glyph run
                    let brush_rgba = glyph_run.style().brush;
                    let brush_color = Color::from_rgba8(
                        brush_rgba[0],
                        brush_rgba[1],
                        brush_rgba[2],
                        brush_rgba[3],
                    );

                    self.scene
                        .draw_glyphs(&font)
                        .font_size(run_font_size)
                        .transform(kurbo::Affine::translate((rect.x, rect.y)))
                        .glyph_transform(glyph_xform)
                        .normalized_coords(coords.as_slice())
                        .brush(brush_color)
                        .hint(true)
                        .draw(
                            peniko::Fill::NonZero,
                            fill_glyphs.into_iter(),
                        );
                }
            }
        }
    }

    fn fill_shape(
        &mut self,
        path: &kurbo::BezPath,
        brush: &peniko::Brush,
        transform: Option<kurbo::Affine>,
    ) {
        self.scene.fill(
            peniko::Fill::NonZero,
            transform.unwrap_or(kurbo::Affine::IDENTITY),
            brush,
            None,
            path,
        );
    }

    fn stroke_shape(
        &mut self,
        path: &kurbo::BezPath,
        brush: &peniko::Brush,
        width: f64,
        transform: Option<kurbo::Affine>,
    ) {
        self.scene.stroke(
            &kurbo::Stroke::new(width),
            transform.unwrap_or(kurbo::Affine::IDENTITY),
            brush,
            None,
            path,
        );
    }

    fn finish_frame(&mut self) -> Scene {
        std::mem::replace(&mut self.scene, Scene::new())
    }
}
