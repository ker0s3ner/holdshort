/** Coordinates shared with the Rust Center route simulator. Values are
 * [latitude, longitude] for the airports used as procedural route endpoints. */
import coordinates from "../crates/atc-core/data/airport_coords.json";

export const AIRPORT_COORDS = coordinates as unknown as Record<string, [number, number]>;
