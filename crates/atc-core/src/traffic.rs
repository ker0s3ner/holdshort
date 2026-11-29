use crate::aircraft::{AircraftState, WakeCategory};
use crate::sim::{SimEvent, Simulation};
use rand::seq::{IteratorRandom, SliceRandom};
use rand::{Rng, SeedableRng};
use rand::rngs::StdRng;
use serde::{Deserialize, Serialize};

/// One runway end tower has configured for use, and for what - a real
/// airport can run several runways (or both ends of one) at once, each
/// serving departures, arrivals, or both, rather than the whole field
/// funneling through a single active runway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunwayUse {
    pub rwy_ref: String,
    pub end: String,
    pub dep: bool,
    pub arr: bool,
}

/// (ICAO airline code, telephony/brand name spoken on the radio)
pub type Airline = (&'static str, &'static str);

const US_AIRLINES: &[Airline] = &[
    ("AAL", "American"),
    ("UAL", "United"),
    ("DAL", "Delta"),
    ("SWA", "Southwest"),
    ("JBU", "JetBlue"),
    ("ASA", "Alaska"),
    ("FFT", "Frontier"),
    ("SKW", "SkyWest"),
];

const EUROPE_AIRLINES: &[Airline] = &[
    ("RYR", "Ryanair"),
    ("EZY", "EasyJet"),
    ("BAW", "Speedbird"),
    ("DLH", "Lufthansa"),
    ("AFR", "Airfrance"),
    ("KLM", "KLM"),
    ("SAS", "Scandinavian"),
    ("FIN", "Finnair"),
    ("WZZ", "Wizzair"),
    ("NAX", "Norwegian"),
    ("EIN", "Shamrock"),
    ("VLG", "Vueling"),
];

const TURKEY_AIRLINES: &[Airline] = &[("THY", "Turkish"), ("PGT", "Sunturk")];

const UAE_AIRLINES: &[Airline] = &[
    ("UAE", "Emirates"),
    ("ETD", "Etihad"),
    ("FDB", "Flydubai"),
];

const JAPAN_AIRLINES: &[Airline] = &[("ANA", "Allnippon"), ("JAL", "Japanair"), ("SKY", "Skymark")];

const US_AIRPORTS: &[&str] = &["KLAX", "KSFO", "KPHX", "KDEN", "KSEA", "KSAN", "KOAK", "KLAS", "KJFK", "KORD", "KATL", "KDFW"];
const EUROPE_AIRPORTS: &[&str] = &[
    "EGLL", "EGKK", "EGCC", "EDDF", "ENGM", "ESSA", "EFHK", "EKCH", "EETN", "EVRA", "EYVI", "EIDW",
];
const TURKEY_AIRPORTS: &[&str] = &["LTFM", "EGLL", "EDDF", "OMDB"];
const UAE_AIRPORTS: &[&str] = &["OMDB", "LTFM", "EGLL", "EDDF"];
const JAPAN_AIRPORTS: &[&str] = &["RJTT", "RJAA", "RJBB", "RJCC"];

const AIRPORT_CATALOG: &str = include_str!("../data/catalog.json");

#[derive(Deserialize)]
struct CatalogAirport {
    icao: String,
    region: String,
}

/// (ICAO aircraft type, ICAO wake turbulence category letter if "heavy" or
/// "super" - real callsigns append this on the radio, e.g. "United 2356
/// heavy", so it's part of the flight's identity, not just cosmetic.
const AIRCRAFT_TYPES: &[(&str, Option<char>)] = &[
    ("A320", None),
    ("B738", None),
    ("E175", None),
    ("CRJ9", None),
    ("A319", None),
    ("B739", None),
    ("B772", Some('H')),
    ("B789", Some('H')),
    ("A333", Some('H')),
    ("A359", Some('H')),
];

/// Real airlines fly where their network actually goes - American doesn't
/// serve Kaunas and Ryanair doesn't serve JFK - so the airline (and the
/// plausible other end of the flight) is picked from a region-appropriate
/// pool keyed off the controlled airport's own ICAO prefix, not a single
/// global list.
fn region_pools(icao: &str) -> (&'static [Airline], &'static [&'static str], &'static [&'static str]) {
    let icao = icao.to_uppercase();
    if icao.starts_with("LT") {
        (TURKEY_AIRLINES, TURKEY_AIRPORTS, &["Turkey"])
    } else if icao.starts_with("OM") {
        (UAE_AIRLINES, UAE_AIRPORTS, &["United Arab Emirates"])
    } else if icao.starts_with('R') {
        (JAPAN_AIRLINES, JAPAN_AIRPORTS, &["Japan"])
    } else if icao.starts_with('K') || icao.starts_with('C') {
        (US_AIRLINES, US_AIRPORTS, &["United States"])
    } else if icao.starts_with('E') || icao.starts_with('L') {
        (EUROPE_AIRLINES, EUROPE_AIRPORTS, &[
            "Denmark", "Estonia", "Finland", "France", "Germany", "Ireland",
            "Latvia", "Lithuania", "Norway", "Sweden", "United Kingdom",
        ])
    } else {
        (US_AIRLINES, US_AIRPORTS, &["United States"])
    }
}

fn destination_pool(icao: &str) -> Vec<String> {
    let (_, network_airports, countries) = region_pools(icao);
    let catalog: Vec<CatalogAirport> = serde_json::from_str(AIRPORT_CATALOG)
        .expect("airport catalog must contain ICAO and region fields");
    let mut airports: Vec<String> = network_airports.iter().map(|code| (*code).to_string()).collect();
    airports.extend(
        catalog.into_iter()
            .filter(|airport| countries.contains(&airport.region.as_str()))
            .map(|airport| airport.icao),
    );
    airports.sort();
    airports.dedup();
    airports
}

/// Procedurally generates a plausible mix of departure and arrival traffic:
/// picks a random free gate, airline/type/other-airport combination from
/// this airport's region, and spawns either a departure or an arrival on
/// the simulation. Gate occupancy is derived live from the simulation's
/// current aircraft each time (rather than tracked separately), so a gate
/// frees up automatically the moment its aircraft departs or a parked
/// arrival despawns - no manual release bookkeeping to get out of sync.
pub struct TrafficGenerator {
    pub next_spawn_in_s: f64,
    pub spawn_interval_s: f64,
    airlines: &'static [Airline],
    other_airports: Vec<String>,
    rng: StdRng,
    pub arrival_spacing_nm: f64,
}

impl TrafficGenerator {
    pub fn new(spawn_interval_s: f64, airport_icao: &str) -> Self {
        let seed = airport_icao.bytes().fold(0x9E37_79B9_u64, |hash, byte| hash.rotate_left(5) ^ byte as u64);
        Self::new_with_seed_and_spacing(spawn_interval_s, airport_icao, seed, 8.0)
    }

    pub fn new_with_seed(spawn_interval_s: f64, airport_icao: &str, seed: u64) -> Self {
        Self::new_with_seed_and_spacing(spawn_interval_s, airport_icao, seed, 8.0)
    }

    pub fn new_with_seed_and_spacing(spawn_interval_s: f64, airport_icao: &str, seed: u64, arrival_spacing_nm: f64) -> Self {
        let (airlines, _, _) = region_pools(airport_icao);
        let other_airports = destination_pool(airport_icao);
        TrafficGenerator {
            next_spawn_in_s: spawn_interval_s,
            spawn_interval_s,
            airlines,
            other_airports,
            rng: StdRng::seed_from_u64(seed),
            arrival_spacing_nm,
        }
    }

    pub fn tick(
        &mut self,
        dt_s: f64,
        sim: &mut Simulation,
        runways: &[RunwayUse],
    ) -> Option<SimEvent> {
        self.next_spawn_in_s -= dt_s;
        if self.next_spawn_in_s > 0.0 {
            return None;
        }
        self.next_spawn_in_s = self.spawn_interval_s;

        // Never spawn a new arrival or departure onto a runway end while
        // another aircraft is already using it - that's how two aircraft
        // end up occupying the same runway at once. With several active
        // runway ends configured, an occupied one just drops out of this
        // tick's candidate list rather than blocking every spawn.
        let is_occupied = |rwy_ref: &str| {
            sim.aircraft.values().any(|a| {
                a.flight_plan.assigned_runway == rwy_ref
                    && matches!(
                        a.state,
                        AircraftState::TakeoffRoll
                            | AircraftState::LinedUp
                            | AircraftState::LandingRollout
                    )
            })
        };

        let mut rng = &mut self.rng;
        let dep_candidates: Vec<&RunwayUse> =
            runways.iter().filter(|r| r.dep && !is_occupied(&r.rwy_ref)).collect();
        let arr_candidates: Vec<&RunwayUse> =
            runways.iter().filter(|r| r.arr && !is_occupied(&r.rwy_ref)).collect();
        if dep_candidates.is_empty() && arr_candidates.is_empty() {
            return None;
        }
        let is_arrival = if dep_candidates.is_empty() {
            true
        } else if arr_candidates.is_empty() {
            false
        } else {
            rng.gen_bool(0.5)
        };
        let chosen = if is_arrival {
            *arr_candidates.choose(&mut rng).unwrap()
        } else {
            *dep_candidates.choose(&mut rng).unwrap()
        };
        let runway_ref = chosen.rwy_ref.as_str();
        let departure_end = chosen.end.as_str();
        if is_arrival && sim.aircraft.values().any(|aircraft| {
            aircraft.flight_plan.assigned_runway == runway_ref
                && matches!(aircraft.state, AircraftState::OnApproach | AircraftState::LandingRollout)
                && {
                    let dx = aircraft.x - sim.graph.nodes[&aircraft.route[0]].x;
                    let dy = aircraft.y - sim.graph.nodes[&aircraft.route[0]].y;
                    (dx * dx + dy * dy).sqrt() < self.arrival_spacing_nm * 1852.0
                }
        }) {
            // Keep arrivals separated on the same final. A scenario can
            // still inject tighter spacing deliberately; procedural traffic
            // should not manufacture a conflict by default.
            return None;
        }
        let occupied: Vec<String> = sim
            .aircraft
            .values()
            .map(|a| a.flight_plan.assigned_gate.clone())
            .collect();
        let free_gates: Vec<String> = sim
            .airport
            .parking_positions
            .iter()
            .map(|p| p.ref_.clone())
            .filter(|g| !g.is_empty() && !occupied.contains(g))
            .collect();
        let Some(gate) = free_gates.choose(&mut rng) else {
            return None;
        };

        let (airline, _name) = self.airlines.choose(&mut rng).unwrap();
        let flight_no: u32 = rng.gen_range(100..9999);
        // Widebodies are the exception, not the rule, even at a busy hub -
        // most movements on any given day are narrowbody.
        let (ac_type, wake_category) = if rng.gen_bool(0.15) {
            *AIRCRAFT_TYPES
                .iter()
                .filter(|(_, cat)| cat.is_some())
                .choose(&mut rng)
                .unwrap()
        } else {
            *AIRCRAFT_TYPES
                .iter()
                .filter(|(_, cat)| cat.is_none())
                .choose(&mut rng)
                .unwrap()
        };
        let callsign = match wake_category {
            Some(c) => format!("{airline}{flight_no}{c}"),
            None => format!("{airline}{flight_no}"),
        };
        let other_airport = self
            .other_airports
            .iter()
            .filter(|a| *a != &sim.airport.icao)
            .choose(&mut rng)
            .unwrap_or(&self.other_airports[0]);

        if is_arrival {
            if let Ok(()) =
                sim.spawn_arrival(&callsign, ac_type, runway_ref, departure_end, gate)
            {
                if let Some(ac) = sim.aircraft.get_mut(&callsign) {
                    ac.flight_plan.origin = other_airport.to_string();
                    ac.flight_plan.route = format!("{} DCT {}", other_airport, sim.airport.icao);
                    ac.flight_plan.wake_category = match wake_category {
                        Some('H') => WakeCategory::Heavy,
                        _ => WakeCategory::Medium,
                    };
                    ac.flight_plan.remarks = "PROCEDURAL TRAFFIC".to_string();
                }
            }
            None
        } else if let Ok(()) =
            sim.spawn_departure(&callsign, ac_type, gate, runway_ref, departure_end)
        {
            if let Some(ac) = sim.aircraft.get_mut(&callsign) {
                ac.flight_plan.destination = other_airport.to_string();
                if let Some(route) = crate::airways::plan_route(&sim.airport.icao, other_airport) {
                    ac.flight_plan.route = route.route;
                    ac.filed_route_waypoints = route.waypoints;
                    ac.filed_route_index = 0;
                } else {
                    ac.flight_plan.route = format!("{} DCT {}", sim.airport.icao, other_airport);
                }
                ac.flight_plan.wake_category = match wake_category {
                    Some('H') => WakeCategory::Heavy,
                    _ => WakeCategory::Medium,
                };
                ac.flight_plan.remarks = "PROCEDURAL TRAFFIC".to_string();
            }
            Some(SimEvent {
                callsign,
                message: format!("at gate {gate}, request pushback"),
            })
        } else {
            None
        }
    }
}
