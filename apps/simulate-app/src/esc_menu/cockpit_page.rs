//! The flat page of the cockpit on the overlay, drawn as the hub is and in its place.

use sim_cockpit_page::Drawing;
use sim_render::VectorVertex;

use super::flight_chrome::tessellate_attribution_overlay;
use super::scene::tessellate;
use crate::error::AppSimError;

/// What the page last drawn was made of: nothing is drawn anew while it is the same.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct DrawnPage {
    surface_px: [u32; 2],
    drawing: Drawing,
    attribution: Option<String>,
}

impl DrawnPage {
    pub(super) fn new(drawing: &Drawing, attribution: Option<&str>, surface_px: [u32; 2]) -> Self {
        Self {
            surface_px,
            drawing: drawing.clone(),
            attribution: attribution.map(str::to_owned),
        }
    }

    pub(super) fn is_of(
        &self,
        drawing: &Drawing,
        attribution: Option<&str>,
        surface_px: [u32; 2],
    ) -> bool {
        self.surface_px == surface_px
            && self.attribution.as_deref() == attribution
            && self.drawing == *drawing
    }
}

/// Tessellates `drawing` for a `surface_px` window, with the required Google 3D Tiles
/// `attribution` over it while the tiles are shown.
pub(super) fn tessellate_page(
    drawing: &Drawing,
    attribution: Option<&str>,
    surface_px: [u32; 2],
) -> Result<Vec<VectorVertex>, AppSimError> {
    let mut vertices = Vec::new();
    for scene in drawing.scenes()? {
        vertices.extend(tessellate(&scene, drawing.size, surface_px)?);
    }
    if let Some(text) = attribution {
        vertices.extend(tessellate_attribution_overlay(text, surface_px)?);
    }
    Ok(vertices)
}

#[cfg(test)]
mod tests {
    use sim_cockpit_page::{Drawing, Rect, Rgba8, Shape, Sheet};

    use super::{DrawnPage, tessellate_page};
    use crate::error::AppSimError;
    use crate::esc_menu::flight_chrome::tessellate_attribution_overlay;
    use crate::esc_menu::{attribution_bottom_px, joined_credits};

    /// A page that is one rectangle of 100 by 50 pixels at the pixel (200, 300).
    fn one_rectangle() -> Drawing {
        let rect = Rect::new(200.0, 300.0, 100.0, 50.0);
        Drawing {
            size: [1280.0, 800.0],
            sheets: vec![Sheet {
                clip: Rect::new(0.0, 0.0, 1280.0, 800.0),
                shapes: vec![Shape::Box {
                    rect,
                    fill: Some(Rgba8::rgba(20, 30, 40, 255)),
                    edge: None,
                }],
            }],
        }
    }

    #[test]
    fn a_pixel_of_the_page_is_a_pixel_of_the_window() -> Result<(), AppSimError> {
        let vertices = tessellate_page(&one_rectangle(), None, [1280, 800])?;
        assert!(!vertices.is_empty());
        for axis in [0, 1] {
            let along = vertices.iter().map(|vertex| vertex.pos_px[axis]);
            let least = along.clone().fold(f32::INFINITY, f32::min);
            let most = along.fold(f32::NEG_INFINITY, f32::max);
            let wanted = [[200.0, 300.0], [300.0, 350.0]][axis];
            // The edge is smoothed over up to a pixel to either side.
            assert!((least - wanted[0]).abs() <= 1.5, "{least} for {wanted:?}");
            assert!((most - wanted[1]).abs() <= 1.5, "{most} for {wanted:?}");
        }
        Ok(())
    }

    #[test]
    fn the_attribution_lies_over_the_page_and_ends_where_the_page_is_told()
    -> Result<(), AppSimError> {
        let surface = [1280, 800];
        let page = one_rectangle();
        let without = tessellate_page(&page, None, surface)?;
        let with = tessellate_page(&page, Some("Google, Vexcel"), surface)?;
        assert!(with.len() > without.len());
        let bottom = attribution_bottom_px("Google, Vexcel", surface);
        let caption = with.iter().skip(without.len());
        assert!(caption.clone().all(|vertex| vertex.pos_px[1] <= bottom));
        // It is one line of small print, and not a third of the window.
        assert!(bottom < 40.0, "{bottom}");
        assert!(attribution_bottom_px("", surface).abs() < f32::EPSILON);
        Ok(())
    }

    #[test]
    fn a_long_credit_does_not_push_another_out() -> Result<(), AppSimError> {
        let surface = [1280, 800];
        let google = "Google, Vexcel, Airbus, Landsat ".repeat(40);
        let maps = ["OpenFreeMap", "OpenStreetMap contributors"];
        let both = joined_credits(Some(google.clone()), &maps).unwrap_or_default();
        let alone = joined_credits(None, &maps).unwrap_or_default();
        assert_eq!(alone, "OpenFreeMap, OpenStreetMap contributors");
        assert_eq!(joined_credits(Some(String::new()), &[]), None);

        let bottom = |text: &str| attribution_bottom_px(text, surface);
        let line = bottom(&alone) - bottom_of_nothing(surface);
        assert!((bottom(&both) - bottom(&google) - line).abs() < 0.01);
        let lettered = |text: &str| tessellate_attribution_overlay(text, surface);
        let sum = lettered(&google)?.len() + lettered(&alone)?.len();
        assert_eq!(lettered(&both)?.len(), sum);
        Ok(())
    }

    /// Where the first line of a caption begins.
    fn bottom_of_nothing(surface: [u32; 2]) -> f32 {
        let lines = |text: &str| attribution_bottom_px(text, surface);
        2.0 * lines("a") - lines("a\nb")
    }

    #[test]
    fn a_page_is_drawn_anew_when_anything_of_it_changes() {
        let page = one_rectangle();
        let drawn = DrawnPage::new(&page, Some("Google"), [1280, 800]);
        assert!(drawn.is_of(&page, Some("Google"), [1280, 800]));
        assert!(!drawn.is_of(&page, None, [1280, 800]));
        assert!(!drawn.is_of(&page, Some("Google"), [1280, 801]));
        let mut other = page;
        other.sheets.clear();
        assert!(!drawn.is_of(&other, Some("Google"), [1280, 800]));
    }
}
