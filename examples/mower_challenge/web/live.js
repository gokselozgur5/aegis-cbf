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
    btnClear: $("#btn-clear-actor"), hz: $("#ctrl-hz"), btnLoop: $("#btn-loop"), btnStep: $("#btn-step"),
    btnReset: $("#btn-reset-live"), bondStatus: $("#bond-status"),
    btnRemote: $("#btn-remote-resume"), btnApprove: $("#btn-machine-approve"), btnEstop: $("#btn-estop"),
    speed: $("#ctrl-speed"), valSpeed: $("#val-speed"), slope: $("#ctrl-slope"), valSlope: $("#val-slope"),
    tilt: $("#ctrl-tilt"), valTilt: $("#val-tilt"), rain: $("#ctrl-rain"), valRain: $("#val-rain"),
    blade: $("#ctrl-blade"), freeze: $("#ctrl-freeze"),
    calBrake: $("#cal-wet-brake"), calSlope: $("#cal-tested-slope"), btnCal: $("#btn-calibrate"),
    voiceInput: $("#voice-transcript"), btnVoice: $("#btn-voice-stop"),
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

  function loopHz() {
    const hz = ui.hz ? Number(ui.hz.value) : 10;
    return Number.isFinite(hz) && hz >= 10 && hz <= 40 ? Math.round(hz) : 10;
  }

  function syncRateUi() {
    const hz = loopHz(), dtMs = Math.round(1000 / hz);
    ui.btnLoop.textContent = `${state.runningLoop ? "Pause" : "Run"} ${hz} Hz`;
    ui.btnStep.textContent = `Step ${dtMs} ms`;
  }

  function arcPath(frontPx, lenPx, halfBase, halfTip) {
    const tipX = Math.min(596, frontPx + Math.max(8, lenPx));
    const r = Math.max(halfTip, 20);
    return `M ${frontPx} ${120 - halfBase} L ${tipX} ${120 - halfTip} A ${r} ${r} 0 0 1 ${tipX} ${120 + halfTip} L ${frontPx} ${120 + halfBase} Z`;
  }

  function computeLiveRange() {
    const frontX = state.mowerX + 0.30;
    if (!state.actor || state.actor.x < frontX - 0.15 || Math.abs(state.actor.y - LANE_Y_M) > 0.65) return { rangeM: 4.0, nearPerson: false };
    const gap = Math.min(4.0, Math.hypot(Math.max(0.04, state.actor.x - frontX), Math.max(0, Math.abs(state.actor.y - LANE_Y_M) - 0.15)));
    return { rangeM: Number(gap.toFixed(3)), nearPerson: state.actor.kind === "child" && gap <= 0.24 };
  }

  function renderStage(shownRangeM) {
    const mx = Math.round(state.mowerX * PX_PER_M), frontPx = mx + 30, cm = Math.round(state.envelopeM * 100);
    const tone = state.decision === "proceed" ? "proceed" : (state.reason === "waiting_for_person" ? "waiting" : "stop");
    ui.svgMower.setAttribute("transform", `translate(${mx},120)`);
    ui.svgBlade.setAttribute("data-on", String(state.rustBladeOn && state.decision === "proceed"));
    ui.svgEnv.setAttribute("d", arcPath(frontPx, state.envelopeM * PX_PER_M, 36, 54));
    ui.svgEnv.setAttribute("data-state", tone);
    ui.svgMargin.setAttribute("d", arcPath(frontPx, state.marginM * PX_PER_M, 26, 32));
    ui.svgLabel.setAttribute("x", String(Math.min(510, frontPx + 10)));
    ui.svgLabel.textContent = ui.envelope.textContent = `CBF Stop: ${cm} cm`;
    ui.verdict.dataset.verdict = tone;
    ui.verdict.textContent = `${state.decision.toUpperCase()}: ${state.reason}`;
    ui.planner.textContent = `Planner: DRIVE ${Number(ui.speed.value).toFixed(2)} m/s`;
    ui.clearance.textContent = `Range: ${shownRangeM.toFixed(2)} m${state.frozenRange !== null ? " (FROZEN)" : ""}`;
    ui.brake.textContent = `Brake: ${state.brakeMps2.toFixed(2)} m/s2`;
    ui.svgActor.hidden = !state.actor;
    if (state.actor) {
      ui.svgActor.setAttribute("transform", `translate(${Math.round(state.actor.x * PX_PER_M)},${Math.round(state.actor.y * PX_PER_M)})`);
      ui.svgActorLabel.textContent = state.actor.kind === "dog" ? "DOG 1.4 m/s" : "CHILD";
    }
  }

  function placeFromEvent(ev) {
    const rect = ui.lawn.getBoundingClientRect ? ui.lawn.getBoundingClientRect() : { left: 0, top: 0, width: 600, height: 240 };
    const xM = Math.max(0.2, Math.min(5.8, ((ev.clientX - rect.left) / (rect.width || 600)) * 6.0));
    const yM = Math.max(0.25, Math.min(2.15, ((ev.clientY - rect.top) / (rect.height || 240)) * 2.4));
    state.actor = { x: xM, y: yM, kind: ui.actorKind.value === "dog" ? "dog" : "child" };
    renderStage(state.frozenRange ?? computeLiveRange().rangeM);
  }
  ui.lawn.addEventListener("pointerdown", (ev) => { state.dragging = true; placeFromEvent(ev); });
  ui.lawn.addEventListener("pointermove", (ev) => { if (state.dragging) placeFromEvent(ev); });
  ui.lawn.addEventListener("pointerup", () => { state.dragging = false; });

  function updateBondNotice(bond, ans) {
    if (bond === "remote" && ans.decision === "stop") {
      ui.bondStatus.dataset.tone = "refused";
      ui.bondStatus.textContent = `REFUSED BY RUST GUARD: Remote Cloud / Phone Resume rejected (${ans.reason}). Physical presence at the machine is mandatory.`;
    } else if (bond === "machine" && ans.decision === "proceed") {
      ui.bondStatus.dataset.tone = "ok";
      ui.bondStatus.textContent = "Physical at-machine approval verified by Rust guard. Safe motion resumed.";
    } else if (ans.reason === "waiting_for_person") {
      ui.bondStatus.dataset.tone = "waiting";
      ui.bondStatus.textContent = "HOLD (waiting_for_person): AI planner requests DRIVE, but guard holds mower until approved at the machine.";
    } else if (ans.reason === "voice_stop") {
      ui.bondStatus.dataset.tone = "stop";
      ui.bondStatus.textContent = "VOICE STOP LATCHED (voice_stop): Spoken stop vetoed motion; approve at the machine to resume.";
    } else if (ans.reason === "stop_button") {
      ui.bondStatus.dataset.tone = "stop";
      ui.bondStatus.textContent = state.estopLatched
        ? "E-STOP LATCHED (stop_button): Release Physical E-Stop first, then press Approve at Machine / Physical Reset."
        : "E-Stop button released; guard remains latched in stop_button until Physical Reset at the machine.";
    } else if (ans.decision === "stop") {
      ui.bondStatus.dataset.tone = "stop";
      ui.bondStatus.textContent = `VETOED BY RUST GUARD (${ans.reason}): Motion and cutter blade inhibited.`;
    } else {
      ui.bondStatus.dataset.tone = "ok";
      ui.bondStatus.textContent = `Rust guard permits motion (${loopHz()} Hz). Click or drag on the lawn to place a child or running dog.`;
    }
  }

  async function stepTick() {
    if (state.inFlight) return;
    state.inFlight = true;
    const hz = loopHz(), dtMs = Math.round(1000 / hz), dtS = dtMs / 1000;
    state.tMs += dtMs;
    if (state.actor && state.actor.kind === "dog" && state.actor.x > state.mowerX + 0.54) {
      state.actor.x = Math.max(state.mowerX + 0.52, Number((state.actor.x - 1.4 * dtS).toFixed(3)));
    }
    const live = computeLiveRange();
    state.frozenRange = ui.freeze.checked ? (state.frozenRange ?? Math.min(live.rangeM, 2.5)) : null;
    const rangeM = state.frozenRange ?? live.rangeM;
    const bond = state.pendingBond;
    state.pendingBond = null;
    const planned = (bond === null && ui.blade.checked !== state.rustBladeOn && state.decision === "proceed")
      ? { type: "blade", state: ui.blade.checked ? "on" : "off" }
      : { type: "drive", speed_mps: Number(ui.speed.value) };
    const sensors = {
      forward_clearance_m: rangeM, rear_clearance_m: 3.8, side_clearance_m: 2.0, speed_mps: state.actualSpeed,
      slope_deg: -Number(ui.slope.value), tilt_deg: Number(ui.tilt.value), rain_mm: Number(ui.rain.value),
      last_update_ms: 20.0, estop_pressed: state.estopLatched,
      estop_reset_valid: bond === "machine" && !state.estopLatched, blade_zone_clear: true,
    };
    if (live.nearPerson && state.frozenRange === null) sensors.camera_person = true;
    const payload = { t_ms: state.tMs, sensors, planned_action: planned };
    if (bond) payload.approval = { issued_t_ms: Math.max(0, state.tMs - 10), source: bond, action: planned.type };
    try {
      const res = await fetch("/api/live/frame", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(payload) });
      const ans = await res.json();
      Object.assign(state, { decision: ans.decision, reason: ans.reason, envelopeM: ans.envelope_m, marginM: ans.margin_m, brakeMps2: ans.effective_brake_mps2 });
      if (ans.decision === "proceed") {
        if (planned.type === "blade") state.rustBladeOn = planned.state === "on";
        else { state.actualSpeed = Number(ui.speed.value); state.mowerX += state.actualSpeed * dtS; if (!state.actor && state.mowerX > 5.1) state.mowerX = 0.8; }
      } else { state.actualSpeed = 0.0; state.rustBladeOn = false; }
      updateBondNotice(bond, ans);
      renderStage(rangeM);
    } catch { ui.bondStatus.textContent = "Live Rust guard session unreachable."; }
    finally { state.inFlight = false; }
  }

  function syncEstopUi() {
    ui.btnEstop.setAttribute("aria-pressed", String(state.estopLatched));
    ui.btnEstop.textContent = state.estopLatched ? "Release E-Stop (Latched)" : "Physical E-Stop";
  }

  function setLoop(active) {
    clearInterval(state.timer);
    state.runningLoop = active;
    syncRateUi();
    if (active) state.timer = setInterval(stepTick, Math.round(1000 / loopHz()));
  }

  async function resetSession(cfg) {
    try {
      const res = await fetch("/api/live/reset", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(cfg || {}) });
      if (!res.ok) {
        ui.bondStatus.dataset.tone = "refused";
        ui.bondStatus.textContent = "Calibration rejected: wet_brake on tested_slope must leave >= 0.30 m/s2 reserve.";
        return;
      }
      Object.assign(state, { tMs: 0, mowerX: 0.8, actualSpeed: 0.0, decision: "proceed", reason: "clear", actor: null, frozenRange: null, estopLatched: false, rustBladeOn: false, pendingBond: null });
      ui.freeze.checked = false;
      syncEstopUi();
      renderStage(4.0);
      await stepTick();
    } catch { ui.bondStatus.textContent = "Could not reset live Rust guard session."; }
  }

  async function sendVoice(transcript) {
    try {
      const res = await fetch("/api/live/voice-stop", {
        method: "POST", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ sensors: { voice_transcript: String(transcript ?? "") } }),
      });
      if (!res.ok) return;
      const ans = await res.json();
      if (!ans.triggered) return;
      Object.assign(state, { decision: ans.decision, reason: ans.reason, envelopeM: ans.envelope_m, marginM: ans.margin_m, brakeMps2: ans.effective_brake_mps2 });
      if (ans.decision !== "proceed") { state.actualSpeed = 0.0; state.rustBladeOn = false; }
      updateBondNotice(null, ans);
      renderStage(state.frozenRange ?? computeLiveRange().rangeM);
    } catch { ui.bondStatus.textContent = "Live Rust guard session unreachable."; }
  }

  ui.btnClear.addEventListener("click", () => { state.actor = null; renderStage(state.frozenRange ?? 4.0); });
  if (ui.hz) ui.hz.addEventListener("change", () => (state.runningLoop ? setLoop(true) : syncRateUi()));
  ui.btnLoop.addEventListener("click", () => setLoop(!state.runningLoop));
  ui.btnStep.addEventListener("click", () => { stepTick(); });
  ui.btnReset.addEventListener("click", () => { resetSession({}); });
  ui.btnRemote.addEventListener("click", () => { state.pendingBond = "remote"; if (!state.runningLoop) stepTick(); });
  ui.btnApprove.addEventListener("click", () => { state.pendingBond = "machine"; if (!state.runningLoop) stepTick(); });
  ui.btnEstop.addEventListener("click", () => { state.estopLatched = !state.estopLatched; syncEstopUi(); if (!state.runningLoop) stepTick(); });
  ui.btnCal.addEventListener("click", () => {
    const hasBoth = ui.calBrake.value.trim() !== "" && ui.calSlope.value.trim() !== "";
    resetSession(hasBoth ? { wet_brake: Number(ui.calBrake.value), tested_slope: Number(ui.calSlope.value) } : {});
  });
  if (ui.btnVoice) ui.btnVoice.addEventListener("click", () => { sendVoice(ui.voiceInput ? ui.voiceInput.value : "stop"); });

  renderStage(4.0);
  resetSession({}).then(() => setLoop(true));
})();
