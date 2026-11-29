use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightRule {
    Departure,
    Arrival,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum WakeCategory {
    Light,
    Medium,
    Heavy,
    Super,
}

/// The position the human controller is actually working this session.
/// Every other position runs on a simple AI timer (see
/// Simulation::apply_automation) so a single-position session still
/// produces a complete, moving traffic flow instead of aircraft stuck
/// waiting forever for a clearance nobody is there to issue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControllerRole {
    /// Legacy alias kept for saved profiles created before Delivery existed.
    Ramp,
    Delivery,
    Ground,
    Tower,
    Approach,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AircraftState {
    AtGate,
    PushingBack,
    ReadyForTaxi,
    TaxiingToRunway,
    HoldingShort,
    LinedUp,
    TakeoffRoll,
    Departed,
    OnApproach,
    LandingRollout,
    TaxiingToGate,
    Parked,
}

impl AircraftState {
    /// Which position is actually responsible for an aircraft in this
    /// phase, so apply_clearance can refuse a clearance from a controller
    /// who isn't working that position - a big airport really does split
    /// ramp/ground/tower, and ground issuing a takeoff clearance isn't a
    /// thing that happens for real just because the button exists.
    pub fn owning_role(self) -> ControllerRole {
        match self {
            AircraftState::AtGate | AircraftState::PushingBack | AircraftState::Parked => {
                ControllerRole::Delivery
            }
            AircraftState::ReadyForTaxi
            | AircraftState::TaxiingToRunway
            | AircraftState::TaxiingToGate => ControllerRole::Ground,
            AircraftState::HoldingShort
            | AircraftState::LinedUp
            | AircraftState::TakeoffRoll
            | AircraftState::LandingRollout => ControllerRole::Tower,
            // Vectoring an arrival down final, or a departure climbing out,
            // is Approach's job in a real facility, not Tower's.
            AircraftState::OnApproach => ControllerRole::Approach,
            AircraftState::Departed => ControllerRole::Center,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlightPlan {
    pub callsign: String,
    pub aircraft_type: String,
    pub rule: FlightRule,
    pub origin: String,
    pub destination: String,
    pub assigned_runway: String,
    pub assigned_gate: String,
    pub squawk: String,
    pub route: String,
    pub sid: Option<String>,
    pub star: Option<String>,
    pub remarks: String,
    pub wake_category: WakeCategory,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aircraft {
    pub callsign: String,
    pub aircraft_type: String,
    pub state: AircraftState,
    pub flight_plan: FlightPlan,
    /// Node id path the aircraft is currently following on the taxi graph.
    pub route: Vec<String>,
    pub route_index: usize,
    /// Route index where the gate_link portion of the route ends and the
    /// taxiway network begins - how far PushingBack actually has to travel
    /// before the aircraft is clear of the gate and ready for an explicit
    /// taxi clearance, rather than treating the whole gate-to-runway route
    /// as "still pushing back".
    pub pushback_end_index: usize,
    /// Route index of the node where an arrival actually clears the
    /// runway onto the taxiway network - LandingRollout stops here and
    /// waits for an explicit taxi clearance instead of rolling straight
    /// through to the gate unprompted. Unused (0) for departures.
    pub runway_exit_index: usize,
    pub x: f64,
    pub y: f64,
    pub heading_deg: f64,
    pub ground_speed_kt: f64,
    /// Altitude in feet above the field - 0 while on the ground. Real
    /// airborne state for OnApproach/Departed, not just a cosmetic field.
    pub altitude_ft: f64,
    /// A controller-assigned heading/altitude/speed, as opposed to the
    /// aircraft's own autopilot default (direct-to-threshold, a standard
    /// glideslope, a standard speed profile) - None means "flying its own
    /// profile", Some means Approach has actually vectored it.
    pub assigned_heading_deg: Option<f64>,
    /// Temporary en-route fix assigned by Center. Once reached, navigation
    /// resumes on the filed route.
    pub direct_to_fix: Option<String>,
    /// Published airway fixes remaining on this aircraft's filed route.
    pub filed_route_waypoints: Vec<String>,
    pub filed_route_index: usize,
    pub assigned_altitude_ft: Option<f64>,
    pub assigned_speed_kt: Option<f64>,
    /// Required before an arrival may transition from OnApproach into
    /// LandingRollout - without it, the aircraft holds short final rather
    /// than landing itself.
    pub cleared_approach: bool,
    /// Sim clock timestamp when this aircraft entered the airborne departure
    /// phase, retained for route timing and handoff/debrief history.
    pub departed_at_s: Option<f64>,
    /// Node id of a hold-short restriction, if any; aircraft will not
    /// proceed past this point until the restriction is cleared.
    pub hold_short_node: Option<String>,
    /// Set by a "hold position" clearance: the aircraft stays stopped
    /// wherever it is (mid-pushback or mid-taxi) regardless of its state,
    /// until a "resume taxi" clearance lifts it. Distinct from
    /// hold_short_node, which stops the aircraft at a specific point rather
    /// than in place.
    pub held: bool,
    pub cleared_for_takeoff: bool,
    pub cleared_to_land: bool,
    pub cleared_pushback: bool,
    /// Ramp's separate "cleared to start engines" step, issued before
    /// pushback - real ramp phraseology, not just cosmetic: pushback can't
    /// be cleared until this is true.
    pub engine_start_approved: bool,
    /// True while an AI-generated readback is being spoken for this
    /// aircraft, so the display can ring whoever is "on frequency".
    pub is_speaking: bool,
    /// Sim clock timestamp (seconds) when this aircraft reached Parked, so
    /// it can be despawned after a realistic gate dwell time.
    pub parked_at_s: Option<f64>,
    /// Sim clock timestamp when this aircraft became ready for the next
    /// clearance an uncontrolled position would issue (ramp's pushback,
    /// tower's takeoff clearance) - None once that's been handled, either
    /// by the human controller or by apply_automation's AI timer.
    pub ready_since_s: Option<f64>,
}

impl Aircraft {
    pub fn target_node(&self) -> Option<&String> {
        self.route.get(self.route_index)
    }

    pub fn is_at_route_end(&self) -> bool {
        self.route_index + 1 >= self.route.len()
    }
}
