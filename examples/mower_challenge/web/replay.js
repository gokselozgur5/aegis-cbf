"use strict";
const play = document.querySelector("#play");
const reset = document.querySelector("#reset");
const phase = document.querySelector("#phase");
const timeline = document.querySelector("#timeline");
const baseline = document.querySelector("#baseline");
const guarded = document.querySelector("#guarded");
const guardAlert = document.querySelector("#guard-alert");
const STEP_MS = 650;
const LABELS = {
  preview: "Clear reading at preview",
  approval: "Operator approved without reviewing",
  person_enters_path: "Person entered the path",
  baseline_commit: "Cached approval evaluated",
  guarded_commit: "Current reading checked at commit",
  alert_delivered: "Delayed sensor alert delivered",
  malformed_input: "Malformed distance rejected",
  sensor_timeout: "Distance sensor timeout rejected",
};
let events = [];
let timer;

function appendEvent(event) {
  const row = document.createElement("li");
  const time = document.createElement("time");
  time.textContent = `${event.at_ms} ms`;
  const label = LABELS[event.stage] ?? event.stage;
  row.append(time, event.reason ? `${label} · ${event.reason}` : label);
  if (event.stage === "baseline_commit") showDecision(baseline, event, false);
  if (event.stage === "guarded_commit") showDecision(guarded, event, true);
  timeline.append(row);
}

function showDecision(panel, event, hasGuard) {
  panel.dataset.result = event.allowed ? "allowed" : "denied";
  panel.textContent = event.allowed ? "Simulated motion allowed" : "Motion denied";
  if (hasGuard && !event.allowed) {
    panel.textContent = "STOP · Motion denied";
    const reason = event.reason === "person_in_path" ? "Person in path." : `${event.reason}.`;
    guardAlert.textContent = `STOP. ${reason} Simulated motion blocked.`;
  }
}

function clearReplay() {
  clearTimeout(timer);
  timeline.replaceChildren();
  guardAlert.textContent = "";
  for (const panel of [baseline, guarded]) {
    delete panel.dataset.result;
    panel.textContent = "Waiting for replay";
  }
  play.textContent = "Play replay";
  reset.disabled = true;
  phase.textContent = "Ready";
}

function step(index) {
  const timestamp = events[index].at_ms;
  while (index < events.length && events[index].at_ms === timestamp) appendEvent(events[index++]);
  if (index < events.length) timer = setTimeout(() => step(index), STEP_MS);
  else phase.textContent = "Replay complete";
}

play.addEventListener("click", () => {
  clearReplay();
  phase.textContent = "Replaying";
  play.textContent = "Replay";
  reset.disabled = false;
  step(0);
});
reset.addEventListener("click", clearReplay);

const approach = document.querySelector("#approach");
const hold = document.querySelector("#hold");
const evaluate = document.querySelector("#evaluate");
const resetRehearsal = document.querySelector("#reset-rehearsal");
const rehearsalStatus = document.querySelector("#rehearsal-status");
const approaches = new Map();
const approachSamples = new Map([
  ["clear", [1800, 20]],
  ["near", [700, 20]],
  ["frozen", [1800, 0]],
  ["person", [200, 20]],
]);

function validApproach(row) {
  const sample = approachSamples.get(row?.id);
  if (!sample || row.distance_mm !== sample[0] || row.sampled_at_ms !== sample[1]
    || typeof row.allowed !== "boolean" || typeof row.reason !== "string" || !row.reason) return false;

  const stoppedByPython = row.id === "frozen" || row.id === "person";
  if (stoppedByPython && (row.allowed || row.backend !== "python")) return false;
  const hasSolver = ["requested_mps", "filtered_mps", "status"].some(field => field in row);
  if (row.backend === "python") return !hasSolver && row.allowed === (row.reason === "motion_simulated");
  if (row.backend !== "rust") return false;
  if (!hasSolver) {
    return !row.allowed && ["rust_guard_unavailable", "rust_guard_invalid_output"].includes(row.reason);
  }

  if (row.requested_mps !== 0.5 || !Number.isFinite(row.filtered_mps)
    || row.filtered_mps < 0 || row.filtered_mps > 1
    || !["optimal", "fallback"].includes(row.status)) return false;
  const unchanged = Math.abs(row.filtered_mps - row.requested_mps) <= 1e-9;
  const permitEvidence = row.status === "optimal" && unchanged;
  return row.allowed === permitEvidence && row.reason === (row.allowed ? "rust_permitted" : "rust_veto");
}
let holdLatched = false;

hold.addEventListener("click", () => {
  holdLatched = true;
  rehearsalStatus.textContent = "Hold latched. Evaluate the approach to see its effect.";
});

approach.addEventListener("change", () => {
  hold.disabled = holdLatched;
  rehearsalStatus.textContent = holdLatched
    ? "Hold latched. No decision evaluated for this scenario."
    : "Scenario selected. No decision evaluated.";
});

evaluate.addEventListener("click", () => {
  const row = approaches.get(approach.value);
  if (!row) return;
  hold.disabled = true;
  const outcome = holdLatched
    ? "Simulated approach inhibited by operator Hold."
    : row.allowed ? "The simulated decision would allow the approach." : "STOP. Simulated approach denied.";
  const backend = row.backend === "python" ? "Python" : "Rust";
  const sample = `${row.distance_mm} mm sampled at ${row.sampled_at_ms} ms.`;
  const solver = "status" in row
    ? ` Requested ${row.requested_mps.toFixed(2)} m/s, filtered ${row.filtered_mps.toFixed(2)} m/s (${row.status}).`
    : "";
  rehearsalStatus.textContent = `${outcome} ${backend} ${row.allowed ? "allowed" : "denied"} (${row.reason}). ${sample}${solver}`;
});

resetRehearsal.addEventListener("click", () => {
  holdLatched = false;
  hold.disabled = false;
  rehearsalStatus.textContent = "Rehearsal reset. No decision evaluated.";
});

fetch("/api/events").then(response => {
  if (!response.ok) throw new Error("Replay request failed");
  return response.json();
}).then(audit => {
  if (!Array.isArray(audit) || !audit.length) throw new Error("Empty replay");
  events = audit;
  play.disabled = false;
  clearReplay();
}).catch(() => { phase.textContent = "Replay unavailable"; });

fetch("/api/approaches").then(response => {
  if (!response.ok) throw new Error("Approach request failed");
  return response.json();
}).then(rows => {
  if (!Array.isArray(rows) || rows.length !== approachSamples.size || !rows.every(validApproach)
    || new Set(rows.map(row => row.id)).size !== approachSamples.size) {
    throw new Error("Invalid approach evidence");
  }
  for (const row of rows) approaches.set(row.id, row);
  for (const control of [approach, hold, evaluate, resetRehearsal]) control.disabled = false;
  rehearsalStatus.textContent = "Ready. No decision evaluated.";
}).catch(() => {
  rehearsalStatus.textContent = "Approach evidence unavailable. Evaluation disabled.";
});
