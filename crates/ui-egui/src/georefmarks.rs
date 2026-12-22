//! The marks of the Georeference table's rows on the map (#5324): each row's image point and map point under the
//! row's number, and the fit's miss as a line. Derived from the table every frame, so it holds no state.

use crate::RustGisApp;
use crate::georefcrs::{Rows, number};
use crate::theme::semibold;
use egui::{Align2, Color32, Pos2, Stroke, vec2};
use rustgis_engine::data::raster::Crs;
use rustgis_engine::geom::Coord;
use serde_json::Value;

/// One table row on the map.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Mark {
    /// The row's number in the table, from 1.
    pub number: usize,
    /// The row is switched on: a row left out is drawn dimmed and has no line.
    pub on: bool,
    /// The image point, in longitude and latitude, where the scan is drawn now.
    pub image: Option<Coord>,
    /// The map point, in longitude and latitude.
    pub map: Option<Coord>,
    /// Where the fit places the image point, in longitude and latitude: the end of the residual line.
    pub fitted: Option<Coord>,
}

/// A place on the map's own copy of the world.
fn wrapped(c: Coord) -> Coord {
    Coord::new(crate::mapmenu::wrap_lon(c.x), c.y)
}

/// The marks of `rows`, in `crs`. `image_at` takes a point's column and row in the file's pixels to longitude and
/// latitude; `residuals` are the fit's, one per row, shown only while they are for these rows. A row missing a
/// number, or whose place can't be drawn, leaves out the mark that needs it.
pub(crate) fn marks(rows: &Rows, crs: Crs, image_at: impl Fn(f64, f64) -> Option<Coord>, residuals: Option<&[Value]>) -> Vec<Mark> {
    let transformer = (crs != Crs::LonLat).then(|| crate::coordreadout::layer_conversion(crs)).flatten();
    // Not wrapped onto the map: a place keeps its own longitude, and the end of a line is placed from its start.
    let lonlat = |c: Coord| if crs == Crs::LonLat { Some(c) } else { transformer.as_ref()?.to_lonlat_unnoted(c) };
    rows.iter()
        .enumerate()
        .map(|(i, (on, cells))| {
            let [col, row, x, y] = [0, 1, 2, 3].map(|c| number(&cells[c]));
            let image = col.zip(row).and_then(|(c, r)| image_at(c, r));
            let at = x.zip(y);
            let place = at.and_then(|(x, y)| lonlat(Coord::new(x, y)));
            let map = place.map(wrapped);
            let fitted = residuals
                .filter(|_| *on)
                .and_then(|r| r.get(i))
                .and_then(|r| r["map"].as_array())
                .and_then(|a| Some((a.first()?.as_f64()?, a.get(1)?.as_f64()?)))
                .zip(at)
                .and_then(|((dx, dy), (x, y))| lonlat(Coord::new(x + dx, y + dy)))
                .zip(place)
                // The shortest way from the map point, so a line across the antimeridian is as long as the miss.
                .map(|(end, start)| Coord::new(wrapped(start).x + crate::mapmenu::wrap_lon(end.x - start.x), end.y));
            Mark { number: i + 1, on: *on, image, map, fitted }
        })
        .collect()
}

/// The image point's color (as the points picked have always been) and the map point's.
pub(crate) const IMAGE: Color32 = Color32::from_rgb(0xE5, 0x6A, 0x1A);
pub(crate) const MAP: Color32 = Color32::from_rgb(0x1A, 0x6A, 0xE5);

/// The map point's mark, also the second click of a pick in progress.
pub(crate) fn square(p: &egui::Painter, at: Pos2, fill: Color32, edge: Color32) {
    let square = egui::Rect::from_center_size(at, egui::Vec2::splat(11.0));
    p.rect_filled(square, 1.0, fill);
    p.rect_stroke(square, 1.0, Stroke::new(1.5, edge), egui::StrokeKind::Outside);
}

/// Draws the table's marks: a circle for the image point, a square for the map point (so color isn't the only cue),
/// each under the row's number, and a line from the map point to where the fit puts the image point.
pub(crate) fn paint(app: &RustGisApp, p: &egui::Painter, to_screen: impl Fn(Coord) -> Option<Pos2>) {
    for m in crate::analysispane::georef_marks(app) {
        let dim = |c: Color32| if m.on { c } else { c.gamma_multiply(0.35) };
        if let (Some(from), Some(to)) = (m.map.and_then(&to_screen), m.fitted.and_then(&to_screen)) {
            p.line_segment([from, to], Stroke::new(1.5, dim(Color32::from_rgb(0xD0, 0x2A, 0x2A))));
        }
        if let Some(at) = m.map.and_then(&to_screen) {
            square(p, at, dim(MAP), dim(Color32::WHITE));
            // On the other side of the mark, so a well-fitted row's two numbers don't overlap.
            p.text(at + vec2(-9.0, -9.0), Align2::RIGHT_BOTTOM, m.number.to_string(), semibold(11.0), dim(MAP));
        }
        if let Some(at) = m.image.and_then(&to_screen) {
            p.circle_filled(at, 6.0, dim(IMAGE));
            p.circle_stroke(at, 6.0, Stroke::new(1.5, dim(Color32::WHITE)));
            p.text(at + vec2(9.0, -9.0), Align2::LEFT_BOTTOM, m.number.to_string(), semibold(11.0), dim(IMAGE));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(on: bool, cells: [&str; 4]) -> (bool, [String; 4]) {
        (on, cells.map(String::from))
    }

    /// Stands in for `image_at`: the identity, so a pixel's column and row are its longitude and latitude.
    fn grid(col: f64, row: f64) -> Option<Coord> {
        Some(Coord::new(col, row))
    }

    #[test]
    fn every_row_is_marked_with_its_own_number() {
        let rows = vec![row(true, ["1", "2", "10", "20"]), row(true, ["3", "4", "11", "21"]), row(true, ["5", "6", "12", "22"])];
        let marks = marks(&rows, Crs::LonLat, grid, None);
        assert_eq!(marks.iter().map(|m| m.number).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(marks[1].image, Some(Coord::new(3.0, 4.0)));
        assert_eq!(marks[1].map, Some(Coord::new(11.0, 21.0)));
    }

    #[test]
    fn deleting_a_row_renumbers_the_marks_after_it() {
        let mut rows = vec![row(true, ["1", "2", "10", "20"]), row(true, ["3", "4", "11", "21"]), row(true, ["5", "6", "12", "22"])];
        rows.remove(0);
        let marks = marks(&rows, Crs::LonLat, grid, None);
        assert_eq!(
            marks.iter().map(|m| (m.number, m.map)).collect::<Vec<_>>(),
            [(1, Some(Coord::new(11.0, 21.0))), (2, Some(Coord::new(12.0, 22.0)))]
        );
    }

    #[test]
    fn a_row_switched_off_is_kept_dimmed_and_has_no_line() {
        let rows = vec![row(false, ["1", "2", "10", "20"])];
        let residuals = [json!({"pixels": [0.5, 0.5], "map": [1.0, 1.0]})];
        let marks = marks(&rows, Crs::LonLat, grid, Some(&residuals));
        assert_eq!(marks.len(), 1);
        assert!(!marks[0].on);
        assert_eq!(marks[0].fitted, None);
    }

    #[test]
    fn the_line_ends_where_the_fit_puts_the_image_point() {
        // The fit takes the pixel to the map point plus `map`.
        let rows = vec![row(true, ["1", "2", "10", "20"])];
        let residuals = [json!({"pixels": [0.5, 0.5], "map": [0.25, -0.5]})];
        let marks = marks(&rows, Crs::LonLat, grid, Some(&residuals));
        assert_eq!(marks[0].fitted, Some(Coord::new(10.25, 19.5)));
    }

    #[test]
    fn without_residuals_or_for_a_point_the_fit_cant_place_there_is_no_line() {
        let rows = vec![row(true, ["1", "2", "10", "20"]), row(true, ["3", "4", "11", "21"])];
        assert!(marks(&rows, Crs::LonLat, grid, None).iter().all(|m| m.fitted.is_none()));
        let residuals = [Value::Null, json!({"pixels": [0.0, 0.0], "map": [0.0, 0.0]})];
        let marks = marks(&rows, Crs::LonLat, grid, Some(&residuals));
        assert_eq!(marks[0].fitted, None);
        assert_eq!(marks[1].fitted, Some(Coord::new(11.0, 21.0)));
    }

    #[test]
    fn a_row_that_is_not_all_numbers_leaves_out_the_mark_it_cant_draw() {
        let rows = vec![row(true, ["1", "2", "", ""]), row(true, ["", "", "11", "21"]), row(true, ["x", "4", "12", "y"])];
        let marks = marks(&rows, Crs::LonLat, grid, None);
        assert_eq!((marks[0].image, marks[0].map), (Some(Coord::new(1.0, 2.0)), None));
        assert_eq!((marks[1].image, marks[1].map), (None, Some(Coord::new(11.0, 21.0))));
        assert_eq!((marks[2].image, marks[2].map), (None, None));
    }

    #[test]
    fn a_map_point_past_180_degrees_is_drawn_on_the_map_beside_its_image_mark() {
        let rows = vec![row(true, ["1", "2", "300", "20"])];
        let residuals = [json!({"pixels": [0.0, 0.0], "map": [1.0, 0.0]})];
        let marks = marks(&rows, Crs::LonLat, grid, Some(&residuals));
        assert_eq!(marks[0].map, Some(Coord::new(-60.0, 20.0)));
        assert_eq!(marks[0].fitted, Some(Coord::new(-59.0, 20.0)));
    }

    /// Drawing places no data: a frame's conversions must not reach a later report of the systems converted through.
    #[test]
    fn drawing_the_marks_notes_no_conversion() {
        let _ = rustgis_engine::data::raster::crs::take_converted();
        let rows = vec![row(true, ["1", "2", "500000", "4649776"])];
        let marks = marks(&rows, Crs::Epsg(32618), grid, None);
        assert!(marks[0].map.is_some());
        assert!(rustgis_engine::data::raster::crs::take_converted().is_empty());
    }

    #[test]
    fn a_residual_line_across_the_antimeridian_keeps_its_length() {
        let rows = vec![row(true, ["1", "2", "179.9", "20"])];
        let residuals = [json!({"pixels": [0.0, 0.0], "map": [0.2, 0.0]})];
        let marks = marks(&rows, Crs::LonLat, grid, Some(&residuals));
        let (from, to) = (marks[0].map.unwrap(), marks[0].fitted.unwrap());
        assert!((to.x - from.x - 0.2).abs() < 1e-9, "{from:?} {to:?}");
    }

    #[test]
    fn a_row_in_a_projected_system_is_drawn_where_it_lies_in_longitude_and_latitude() {
        // 1 113 194.9 m east of Web Mercator's origin is 10° east, on the equator.
        let rows = vec![row(true, ["1", "2", "1113194.9", "0"])];
        let marks = marks(&rows, Crs::WebMercator, grid, None);
        let at = marks[0].map.expect("a place on the equator is on the map");
        assert!((at.x - 10.0).abs() < 1e-3 && at.y.abs() < 1e-9, "{at:?}");
    }
}
