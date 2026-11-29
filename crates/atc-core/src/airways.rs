use serde::Deserialize;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::sync::OnceLock;

const AIRWAYS_JSON: &str = include_str!("../data/airways.json");
const MAX_AIRWAY_CONNECTOR_NM: f64 = 100.0;

#[derive(Debug, Clone)]
pub struct FiledAirwayRoute {
    pub route: String,
    /// Ordered route fixes flown after departure and before the destination.
    pub waypoints: Vec<String>,
}

#[derive(Deserialize)]
struct AirwayData {
    routes: HashMap<String, Vec<String>>,
}

#[derive(Clone)]
struct Link {
    to: String,
    airway: String,
    distance_nm: f64,
}

#[derive(Clone)]
struct QueueEntry {
    point: String,
    cost: f64,
}

impl PartialEq for QueueEntry {
    fn eq(&self, other: &Self) -> bool {
        self.point == other.point && self.cost == other.cost
    }
}
impl Eq for QueueEntry {}
impl PartialOrd for QueueEntry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for QueueEntry {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .cost
            .total_cmp(&self.cost)
            .then_with(|| self.point.cmp(&other.point))
    }
}

fn graph() -> &'static HashMap<String, Vec<Link>> {
    static GRAPH: OnceLock<HashMap<String, Vec<Link>>> = OnceLock::new();
    GRAPH.get_or_init(|| {
        let data: AirwayData = serde_json::from_str(AIRWAYS_JSON)
            .expect("airways.json must contain published Finnish airway routes");
        let mut graph: HashMap<String, Vec<Link>> = HashMap::new();
        for (airway, points) in data.routes {
            for pair in points.windows(2) {
                let (Some(a), Some(b)) = (
                    crate::airport_coords::geographic_point(&pair[0]),
                    crate::airport_coords::geographic_point(&pair[1]),
                ) else {
                    continue;
                };
                let distance_nm = great_circle_nm(a, b);
                graph.entry(pair[0].clone()).or_default().push(Link {
                    to: pair[1].clone(),
                    airway: airway.clone(),
                    distance_nm,
                });
                graph.entry(pair[1].clone()).or_default().push(Link {
                    to: pair[0].clone(),
                    airway: airway.clone(),
                    distance_nm,
                });
            }
        }
        graph
    })
}

/// Find a shortest published airway path between airports which are close
/// enough to connect to the Finnish route network. Flights outside the
/// network keep the direct-route fallback used by the simulator.
pub fn plan_route(origin: &str, destination: &str) -> Option<FiledAirwayRoute> {
    let graph = graph();
    let origin_xy = crate::airport_coords::geographic_point(origin)?;
    let destination_xy = crate::airport_coords::geographic_point(destination)?;
    // Seed every nearby network point, rather than choosing just the nearest
    // one. Finland's published routes have disconnected components, so the
    // closest entry/exit pair is not always connected even when another pair is.
    let mut starts: Vec<_> = graph
        .keys()
        .filter_map(|point| {
            let coordinate = crate::airport_coords::geographic_point(point)?;
            let connector = great_circle_nm(origin_xy, coordinate);
            (connector <= MAX_AIRWAY_CONNECTOR_NM)
                .then(|| (point.clone(), connector))
        })
        .collect();
    starts.sort_by(|a, b| a.0.cmp(&b.0));
    if starts.is_empty() {
        return None;
    }

    let mut distances = HashMap::new();
    let mut sources = HashMap::new();
    let mut previous: HashMap<String, (String, String)> = HashMap::new();
    let mut queue = BinaryHeap::new();
    for (point, connector) in starts {
        distances.insert(point.clone(), connector);
        sources.insert(point.clone(), point.clone());
        queue.push(QueueEntry { point, cost: connector });
    }
    let mut best_goal: Option<(String, f64)> = None;
    while let Some(current) = queue.pop() {
        if current.cost > *distances.get(&current.point).unwrap_or(&f64::INFINITY) {
            continue;
        }
        if best_goal
            .as_ref()
            .is_some_and(|(_, best_cost)| current.cost >= *best_cost)
        {
            continue;
        }
        if let Some(coordinate) = crate::airport_coords::geographic_point(&current.point) {
            let connector = great_circle_nm(coordinate, destination_xy);
            if connector <= MAX_AIRWAY_CONNECTOR_NM {
                let total = current.cost + connector;
                if best_goal.as_ref().is_none_or(|(best_point, best_cost)| {
                    total < *best_cost || (total == *best_cost && current.point < *best_point)
                }) {
                    best_goal = Some((current.point.clone(), total));
                }
            }
        }
        for link in graph.get(&current.point).into_iter().flatten() {
            let candidate = current.cost + link.distance_nm;
            if candidate < *distances.get(&link.to).unwrap_or(&f64::INFINITY) {
                distances.insert(link.to.clone(), candidate);
                previous.insert(
                    link.to.clone(),
                    (current.point.clone(), link.airway.clone()),
                );
                sources.insert(
                    link.to.clone(),
                    sources.get(&current.point)?.clone(),
                );
                queue.push(QueueEntry {
                    point: link.to.clone(),
                    cost: candidate,
                });
            }
        }
    }
    let (goal, _) = best_goal?;
    let start = sources.get(&goal)?.clone();
    if goal == start {
        return None;
    }

    let mut points = vec![goal.clone()];
    let mut airways = Vec::new();
    let mut cursor = goal;
    while cursor != start {
        let (parent, airway) = previous.get(&cursor)?.clone();
        airways.push(airway);
        points.push(parent.clone());
        cursor = parent;
    }
    points.reverse();
    airways.reverse();

    let mut tokens = vec![origin.to_ascii_uppercase(), "DCT".into(), points[0].clone()];
    let mut current_airway = airways.first()?.clone();
    for (edge_index, airway) in airways.iter().enumerate().skip(1) {
        if airway != &current_airway {
            tokens.push(current_airway);
            tokens.push(points[edge_index].clone());
            current_airway = airway.clone();
        }
    }
    tokens.push(current_airway);
    tokens.push(points.last()?.clone());
    tokens.push("DCT".into());
    tokens.push(destination.to_ascii_uppercase());

    Some(FiledAirwayRoute {
        route: tokens.join(" "),
        waypoints: points,
    })
}

fn great_circle_nm(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (lat1, lat2) = (a[0].to_radians(), b[0].to_radians());
    let dlat = (b[0] - a[0]).to_radians();
    let dlon = (b[1] - a[1]).to_radians();
    let h = (dlat / 2.0).sin().powi(2)
        + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * 6_371_000.0 * h.sqrt().atan2((1.0 - h).sqrt()) / 1852.0
}
