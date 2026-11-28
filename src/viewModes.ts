import type { ControllerRole } from "./types";

export type ViewMode = "smr" | "said" | "tower" | "terminal" | "enroute";

export const VIEW_LABELS: Record<ViewMode, string> = {
  smr: "ASDE-X / SMR",
  said: "SAID Reference",
  tower: "Tower Cab",
  terminal: "STARS Terminal Radar",
  enroute: "ERAM Center Radar",
};

/** Display choices follow the station, like CRC: a center position does not
 * get a surface display, while tower/ground can use the cab and SMR. */
export function viewsForRole(role: ControllerRole): ViewMode[] {
  switch (role) {
    case "center":
      return ["enroute"];
    case "approach":
      return ["terminal", "tower"];
    case "tower":
      return ["tower", "smr", "said"];
    case "ground":
    case "delivery":
    case "ramp":
      return ["smr", "said", "tower"];
  }
}

export function defaultViewForRole(role: ControllerRole): ViewMode {
  return viewsForRole(role)[0];
}
