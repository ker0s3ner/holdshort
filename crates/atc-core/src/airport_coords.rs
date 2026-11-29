use std::collections::HashMap;
use std::sync::OnceLock;

const COORDINATES_JSON: &str = include_str!("../data/airport_coords.json");
const ROUTE_FIXES_JSON: &str = include_str!("../data/route_fixes.json");

fn coordinates() -> &'static HashMap<String, [f64; 2]> {
    static COORDINATES: OnceLock<HashMap<String, [f64; 2]>> = OnceLock::new();
    COORDINATES.get_or_init(|| {
        let mut all: HashMap<String, [f64; 2]> = serde_json::from_str(COORDINATES_JSON)
            .expect("airport_coords.json must contain airport ICAO-to-lat/lon pairs");
        let fixes: HashMap<String, [f64; 2]> = serde_json::from_str(ROUTE_FIXES_JSON)
            .expect("route_fixes.json must contain fix-to-lat/lon pairs");
        all.extend(fixes);
        all
    })
}

/// Geographic point for an airport or published en-route waypoint.
pub fn geographic_point(identifier: &str) -> Option<[f64; 2]> {
    coordinates().get(&identifier.to_ascii_uppercase()).copied()
}

/// Convert a known destination airport's geographic point into the current
/// airport's local equirectangular meter plane, matching the converter's
/// projection used by the surface graph.
pub fn route_point_xy(
    identifier: &str,
    reference_lat: f64,
    reference_lon: f64,
) -> Option<(f64, f64)> {
    let [lat, lon] = geographic_point(identifier)?;
    let radius_m = 6_378_137.0;
    let x = (lon - reference_lon).to_radians() * radius_m * reference_lat.to_radians().cos();
    let y = (lat - reference_lat).to_radians() * radius_m;
    Some((x, y))
}
