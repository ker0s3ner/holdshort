import { invoke } from "@tauri-apps/api/core";
import type { Clearance } from "./types";
import { getOllamaModel, getTtsRate, getTtsVoiceName } from "./voiceSettings";
import { humanizeRadioText, resolveVoice, spellCallsign } from "./speech";
import { speakOnChannel } from "./radio";

/** Plain-English phrase for a clearance, used both as the AI prompt seed
 * and as the spoken fallback when no local AI is available. */
export function describeClearance(clearance: Clearance): string {
  if (typeof clearance === "string") {
    switch (clearance) {
      case "EngineStartApproved":
        return "cleared to start engines";
      case "PushbackApproved":
        return "pushback approved";
      case "HoldPosition":
        return "hold position";
      case "ResumeTaxi":
        return "resume taxi";
      case "LineUpAndWait":
        return "line up and wait";
      case "ClearedForTakeoff":
        return "cleared for takeoff";
      case "ClearedToLand":
        return "cleared to land";
      case "GoAround":
        return "go around";
      case "CancelClearance":
        return "disregard, cancel clearance";
      case "ClearedApproach":
        return "cleared approach";
      case "DirectToDestination":
        return "resume direct to your filed destination";
    }
  }
  if ("TaxiToRunway" in clearance) return "taxi to the runway";
  if ("TaxiToGate" in clearance) return `taxi to gate ${clearance.TaxiToGate.gate_ref}`;
  if ("HoldShort" in clearance) return "hold short";
  if ("Vector" in clearance) return `turn heading ${Math.round(clearance.Vector.heading_deg)}`;
  if ("DirectToFix" in clearance) return `proceed direct to ${clearance.DirectToFix.fix}`;
  if ("DescendAndMaintain" in clearance) {
    return `descend and maintain ${Math.round(clearance.DescendAndMaintain.altitude_ft)}`;
  }
  if ("ClimbAndMaintain" in clearance) {
    return `climb and maintain ${Math.round(clearance.ClimbAndMaintain.altitude_ft)}`;
  }
  if ("AssignSpeed" in clearance) return `reduce speed ${Math.round(clearance.AssignSpeed.speed_kt)}`;
  return "roger";
}

/** Best-effort AI-generated pilot readback via a local Ollama + Gemma
 * instance, with a short client-side timeout so a missing/slow local model
 * never blocks the sim - falls back to a standard template readback. */
async function getReadbackText(callsign: string, phrase: string): Promise<string> {
  const fallback = `${phrase}, ${callsign}.`;
  try {
    const prompt =
      `You are an airline pilot on an ATC radio frequency. Your controller just said: ` +
      `"${phrase}". Reply with ONLY a brief, realistic radio readback repeating the ` +
      `instruction and your callsign "${callsign}". No explanation, no quotes, one sentence.`;
    const aiPromise = invoke<string>("ask_ai", { prompt, model: getOllamaModel() });
    const timeout = new Promise<null>((resolve) => setTimeout(() => resolve(null), 4000));
    const result = await Promise.race([aiPromise, timeout]);
    if (typeof result === "string" && result.trim()) return result.trim();
  } catch {
    // Ollama not running or model not pulled - use the template instead.
  }
  return fallback;
}

/** Makes whichever text ends up getting spoken - AI-phrased or the plain
 * template - sound like actual radio traffic: the callsign swapped for its
 * spoken form everywhere it appears (an AI readback repeats it inline, not
 * just at the end like the template), then every remaining runway/gate/
 * flight-number digit spelled out properly. */
function speakableText(callsign: string, text: string): string {
  const spelled = spellCallsign(callsign);
  const withCallsign = text.replace(new RegExp(callsign, "gi"), spelled);
  return humanizeRadioText(withCallsign);
}

/** Speaks a pilot readback for the given clearance via the browser's TTS
 * engine, ringing the aircraft on the display for the duration (the
 * "speaking" indicator) via the backend's is_speaking flag. */
export async function speakReadback(callsign: string, clearance: Clearance) {
  const phrase = describeClearance(clearance);
  const rawText = await getReadbackText(callsign, phrase);
  const text = speakableText(callsign, rawText);

  if (!("speechSynthesis" in window)) return;
  const utter = new SpeechSynthesisUtterance(text);
  utter.rate = getTtsRate();
  const voice = resolveVoice(getTtsVoiceName());
  if (voice) utter.voice = voice;
  const setSpeaking = (speaking: boolean) =>
    invoke("set_speaking", { callsign, speaking }).catch(() => {});
  await speakOnChannel(utter, setSpeaking);
}
