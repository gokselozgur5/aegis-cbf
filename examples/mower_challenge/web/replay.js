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

const hold = document.querySelector("#hold");
const evaluate = document.querySelector("#evaluate");
const resetRehearsal = document.querySelector("#reset-rehearsal");
const rehearsalStatus = document.querySelector("#rehearsal-status");
let holdLatched = false;

hold.addEventListener("click", () => {
  holdLatched = true;
  rehearsalStatus.textContent = "Hold latched. Evaluate the approach to see its effect.";
});

evaluate.addEventListener("click", () => {
  hold.disabled = true;
  rehearsalStatus.textContent = holdLatched
    ? "Simulated approach inhibited by operator Hold. The path was clear and the approach was authorized."
    : "The simulated decision would allow the approach. The path was clear and the approach was authorized.";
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
