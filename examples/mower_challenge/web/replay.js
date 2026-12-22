"use strict";
const play = document.querySelector("#play");
const reset = document.querySelector("#reset");
const phase = document.querySelector("#phase");
const timeline = document.querySelector("#timeline");
const STEP_MS = 650;
let events = [];
let timer;

function appendEvent(event) {
  const row = document.createElement("li");
  const time = document.createElement("time");
  time.textContent = `${event.at_ms} ms`;
  row.append(time, event.stage.replaceAll("_", " "));
  timeline.append(row);
}

function clearReplay() {
  clearTimeout(timer);
  timeline.replaceChildren();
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

fetch("/api/events").then(response => {
  if (!response.ok) throw new Error("Replay request failed");
  return response.json();
}).then(audit => {
  if (!Array.isArray(audit) || !audit.length) throw new Error("Empty replay");
  events = audit;
  play.disabled = false;
  clearReplay();
}).catch(() => { phase.textContent = "Replay unavailable"; });
