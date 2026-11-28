use std::collections::HashMap;
use std::sync::OnceLock;

const COORDINATES_JSON: &str = include_str!("../data/airport_coords.json");

fn coordinates() -> &'static HashMap<String, [f64; 2]> {
    static COORDINATES: OnceLock<HashMap<String, [f64; 2]>> = OnceLock::new();
    COORDINATES.get_or_init(|| {
        serde_json::from_str(COORDINATES_JSON)
            .expect("airport_coords.json must contain ICAO-to-lat/lon pairs")
    })
}

/// Convert a known destination airport's geographic point into the current
/// airport's local equirectangular meter plane, matching the converter's
/// projection used by the surface graph.
pub fn destination_xy(
    icao: &str,
    reference_lat: f64,
    reference_lon: f64,
) -> Option<(f64, f64)> {
    let [lat, lon] = coordinates().get(&icao.to_ascii_uppercase()).copied()?;
    let radius_m = 6_378_137.0;
    let x = (lon - reference_lon).to_radians() * radius_m * reference_lat.to_radians().cos();
    let y = (lat - reference_lat).to_radians() * radius_m;
    Some((x, y))
}
