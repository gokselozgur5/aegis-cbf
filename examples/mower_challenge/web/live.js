"use strict";
(() => {
  const $ = (sel) => document.querySelector(sel);
  const [tabLive, tabReplay, panelLive, panelReplay] = ["#tab-live", "#tab-replay", "#panel-live", "#panel-replay"].map($);
  if (!tabLive || !panelLive) return;

  const ui = {
    verdict: $("#hud-verdict"), planner: $("#hud-planner"), clearance: $("#hud-clearance"),
    envelope: $("#hud-envelope"), brake: $("#hud-brake"), lawn: $("#lawn-svg"),
    svgEnv: $("#svg-envelope"), svgMargin: $("#svg-margin"), svgLabel: $("#svg-envelope-label"),
    svgMower: $("#svg-mower"), svgBlade: $("#svg-blade"), svgActor: $("#svg-actor"),
    svgActorLabel: $("#svg-actor-label"), actorKind: $("#actor-kind"),
    btnClear: $("#btn-clear-actor"), btnLoop: $("#btn-loop"), btnStep: $("#btn-step"),
    btnReset: $("#btn-reset-live"), bondStatus: $("#bond-status"),
    btnRemote: $("#btn-remote-resume"), btnApprove: $("#btn-machine-approve"), btnEstop: $("#btn-estop"),
    speed: $("#ctrl-speed"), valSpeed: $("#val-speed"), slope: $("#ctrl-slope"), valSlope: $("#val-slope"),
    tilt: $("#ctrl-tilt"), valTilt: $("#val-tilt"), rain: $("#ctrl-rain"), valRain: $("#val-rain"),
    blade: $("#ctrl-blade"), freeze: $("#ctrl-freeze"),
    calBrake: $("#cal-wet-brake"), calSlope: $("#cal-tested-slope"), btnCal: $("#btn-calibrate"),
  };

  const PX_PER_M = 100;
  const LANE_Y_M = 1.2;
  const state = {
    tMs: 0, mowerX: 0.8, actualSpeed: 0.0, envelopeM: 0.67, marginM: 0.3, brakeMps2: 1.67,
    decision: "proceed", reason: "clear", runningLoop: true, timer: null, inFlight: false,
    actor: null, dragging: false, frozenRange: null, estopLatched: false,
    rustBladeOn: false, pendingBond: null,
  };

  function setTab(liveActive) {
    tabLive.setAttribute("aria-selected", String(liveActive));
    tabReplay.setAttribute("aria-selected", String(!liveActive));
    panelLive.hidden = !liveActive;
    panelReplay.hidden = liveActive;
  }
  tabLive.addEventListener("click", () => setTab(true));
  tabReplay.addEventListener("click", () => setTab(false));

  function syncLabels() {
    ui.valSpeed.textContent = `${Number(ui.speed.value).toFixed(2)} m/s`;
    ui.valSlope.textContent = `${Number(ui.slope.value).toFixed(1)} deg`;
    ui.valTilt.textContent = `${Number(ui.tilt.value).toFixed(1)} deg`;
    const r = Number(ui.rain.value);
    ui.valRain.textContent = `${r.toFixed(1)} mm (${r > 0 ? "Wet" : "Dry"})`;
  }
  for (const ctrl of [ui.speed, ui.slope, ui.tilt, ui.rain]) ctrl.addEventListener("input", syncLabels);
  syncLabels();
})();
