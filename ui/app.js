// Liriko overlay: draws lyrics from data pushed by the Rust side.
const { invoke } = window.__TAURI__.core;

// Errors go into Liriko's local log (Settings > Window > Copy report). Nothing is sent.
addEventListener("error", (e) => invoke("log_error", { message: `${e.message} (${(e.filename || "").split("/").pop()}:${e.lineno})` }).catch(() => {}));
addEventListener("securitypolicyviolation", (e) => invoke("log_error", { message: `CSP blocked ${e.effectiveDirective}: ${e.blockedURI || "inline"}` }).catch(() => {}));
addEventListener("unhandledrejection", (e) => invoke("log_error", { message: `Unhandled: ${e.reason && (e.reason.stack || e.reason)}` }).catch(() => {}));
const { listen } = window.__TAURI__.event;
const R = window.LirikoRender;

const DEFAULT_ACCENT = "#6cffd4";

let track = null;
let lyr = { status: "idle", lines: [], offset: 0 };
let settings = {};
let art = null;
let statusTimer = null;

const $ = (s) => document.querySelector(s);
const body = document.body;
const statusEl = $("#status");
const toolsOff = $("#tools-off");
const box = $("#box");
const kstage = $("#kstage");
const card = $("#card");
const cover = $("#cover");
const mTitle = $("#m-title");
const mArtist = $("#m-artist");

const classic = new R.Classic({
  line: $("#cur"), text: $("#cur .text"), roman: $("#cur .roman"), trans: $("#cur .trans"),
  next: $("#next .text"), gap: $("#gap"),
});
const pausemark = $("#pausemark");
const badge = $("#badge");
let idleSince = Date.now();
const stage = new R.Stage(kstage, $("#kcol"));

function elapsed() {
  if (!track) return 0;
  let e = track.elapsedSec;
  if (track.playing) e += (Date.now() - track.sampledAtMs) / 1000;
  if (track.durationSec > 0) e = Math.min(e, track.durationSec);
  return e - (lyr.offset || 0);
}

function setStatus(text, fadeAfterMs) {
  clearTimeout(statusTimer);
  statusEl.classList.remove("fade");
  statusEl.textContent = text || "";
  if (!text || !fadeAfterMs) return;
  statusTimer = setTimeout(() => {
    statusEl.classList.add("fade");
    // Then drop the text too: while it is there, the frame and the hover area stay (reportHitRect).
    statusTimer = setTimeout(() => { statusEl.textContent = ""; }, 600); // the fade in style.css
  }, fadeAfterMs);
}

function songLabel() {
  if (!track) return "";
  return track.artist ? `${track.title} by ${track.artist}` : track.title;
}

const PLACEHOLDER = { synced: true, lines: [
  { t: 0, text: "Your lyrics show up here" },
  { t: 2, text: "Drag to place, resize from the edges" },
  { t: 4, text: "Press Lock when it looks right" },
] };

function bump() {
  const el = $("#cur");
  el.classList.remove("enter");
  void el.offsetWidth;
  el.classList.add("enter");
}

let hasContent = false;
function render() {
  const sameSong = track && lyr.trackId === track.id;
  const ready = sameSong && lyr.status === "ok";
  const opts = {
    karaoke: !!settings.karaoke,
    romanize: !!settings.romanize,
    translate: !!settings.translate,
    valign: settings.valign || "bottom",
    stageLines: settings.stageLines || 5,
    latinFirst: !!settings.latinFirst,
  };

  if (settings.layout === "stage") {
    const src = ready ? lyr : settings.moveMode ? PLACEHOLDER : null;
    if (src) {
      const e = src === PLACEHOLDER ? (Date.now() / 1000) % 6 : elapsed();
      const idx = R.lineIndex(src, e, track?.durationSec);
      hasContent = stage.render(src, e, idx, opts);
    } else {
      $("#kcol").textContent = ""; stage.reset(); hasContent = false;
    }
  } else {
    const e = elapsed();
    if (settings.moveMode && !ready) {
      hasContent = classic.render(PLACEHOLDER, 0, 0, { ...opts, placeholder: ["Your lyrics show up here", "Drag to place, then press Lock"] });
    } else if (ready) {
      hasContent = classic.render(lyr, e, R.lineIndex(lyr, e, track?.durationSec), { ...opts, onLineChange: bump });
    } else {
      hasContent = classic.render({ lines: [] }, 0, -1, opts);
    }
  }

  // music paused: dim + mark. No music for a while: fade out completely.
  const playing = !!(track && track.playing);
  const musicPaused = !!track && !playing && ready;
  body.classList.toggle("music-paused", musicPaused && !settings.moveMode);
  if (pausemark.hidden === musicPaused) pausemark.hidden = !musicPaused;
  if (playing || settings.moveMode) idleSince = Date.now();
  const idleMs = (settings.idleHideSecs || 0) * 1000;
  body.classList.toggle("idle", idleMs > 0 && Date.now() - idleSince > idleMs);

  const b = ready ? sourceLabel() : "";
  if (badge.textContent !== b) badge.textContent = b;

  const title = track ? track.title : "";
  const artist = track ? track.artist : "";
  if (mTitle.textContent !== title) mTitle.textContent = title;
  if (mArtist.textContent !== artist) mArtist.textContent = artist;
}

function currentArtUrl() {
  return art && track && art.trackId === track.id ? art.url : "";
}
async function applyArt() {
  const url = currentArtUrl();
  R.applyFrame(body, settings, url);
  if (url) cover.src = url; else cover.removeAttribute("src");
  const accent = settings.artColors && url ? await R.pickAccent(url, DEFAULT_ACCENT) : DEFAULT_ACCENT;
  document.documentElement.style.setProperty("--accent", accent);
}

function sourceLabel() {
  const name = lyr.provider === "musixmatch" ? "Musixmatch" : "LRCLib";
  const kind = R.syncKind(lyr);
  return kind ? `${name}, ${kind}` : name;
}

// ---------- events ----------
function onLyrics(p) {
  const prev = lyr;
  lyr = p || { status: "idle", lines: [], offset: 0 };
  if (typeof toolsOff !== "undefined" && toolsOff) {
    const off = Number(lyr.offset || 0);
    toolsOff.hidden = Math.abs(off) < 0.005;
    toolsOff.textContent = `${off > 0 ? "+" : ""}${off.toFixed(2)}s`;
  }
  classic.reset();
  if (!track || lyr.trackId !== track.id) return;
  const fresh = prev.trackId !== lyr.trackId || prev.status !== lyr.status || prev.candidateIndex !== lyr.candidateIndex;
  if (!fresh) return; // translation arrived or offset changed: no message
  if (lyr.status === "loading") setStatus(`Looking for lyrics: ${songLabel()}`);
  else if (lyr.status === "none") setStatus(`No lyrics found for ${songLabel()}`, 5000);
  else if (lyr.status === "trying") setStatus(R.TRYING_TEXT, 5000);
  else if (lyr.status === "ok") {
    const extra = lyr.candidateCount > 1 ? `, match ${lyr.candidateIndex + 1} of ${lyr.candidateCount}` : "";
    setStatus(settings.miniMode ? "" : `${songLabel()} (${sourceLabel()}${extra})`, 3500);
  }
}

function applySettings(s) {
  const prevArt = settings.artColors;
  settings = s || {};
  const root = document.documentElement.style;
  root.setProperty("--fs", settings.fontScale || 1);
  applyOutline();
  root.setProperty("--main", settings.textColor || "#ffffff");
  body.dataset.align = settings.align || "center";
  body.dataset.valign = settings.valign || "bottom";
  body.dataset.font = settings.font || "bahnschrift";
  body.dataset.layout = settings.layout || "classic";
  body.classList.toggle("move", !!settings.moveMode);
  body.classList.toggle("paused", !!settings.paused);
  body.classList.toggle("mini", !!settings.miniMode);
  body.classList.toggle("no-next", settings.showNext === false);
  body.classList.toggle("spacious", !!settings.spacious);
  R.applyFrame(body, settings, currentArtUrl());
  if (settings.moveMode) body.classList.remove("hovered");
  showToolKeys();
  if (prevArt !== settings.artColors) applyArt();
  classic.reset();
  stage.reset();
}

// Toolbar tooltips show the shortcut as it is set now
function showToolKeys() {
  const keys = settings.hotkeys || {};
  const action = { layout: "stage", move: "unlock" };
  const arrows = { Left: "←", Right: "→", Up: "↑", Down: "↓" };
  for (const b of document.querySelectorAll("#tools button[data-act]")) {
    const key = keys[action[b.dataset.act] || b.dataset.act];
    b.dataset.label ??= b.title;
    b.title = key ? `${b.dataset.label} (${key.split("+").map((k) => arrows[k] || k).join("+")})` : b.dataset.label;
  }
}

// Smart contrast: brighter background behind the lyrics -> stronger outline.
let luma = -1;
function applyOutline() {
  const base = settings.outline ?? 1;
  const boost = luma >= 0 ? 1 + Math.max(0, luma - 0.45) * 2.6 : 1;
  document.documentElement.style.setProperty("--ol", (base * boost).toFixed(2));
  body.classList.toggle("bright-bg", luma > 0.72 && !body.classList.contains("frame-dense"));
}

// Tell Rust where the lyrics are, so "hide on hover" only reacts to them.
let lastRect = "";
function reportHitRect() {
  const hug = body.classList.contains("framed") && settings.frameFit !== "window";
  const el = settings.miniMode || hug ? card : settings.layout === "stage" ? kstage : box;
  // while the toolbar is open, the whole window counts, so you can reach the buttons
  const r = interactive ? { left: 0, top: 0, width: innerWidth, height: innerHeight } : el.getBoundingClientRect();
  const has = (settings.miniMode || hasContent || statusEl.textContent) && !settings.paused;
  body.classList.toggle("blank", !has);
  const v = has ? [r.left, r.top, r.width, r.height].map(Math.round) : [0, 0, 0, 0];
  const k = v.join(",");
  if (k !== lastRect) {
    lastRect = k;
    invoke("set_hit_rect", { x: v[0], y: v[1], w: v[2], h: v[3] }).catch(() => {});
  }
}

// Frame loop. Full speed while lyrics move; 4 fps when nothing can change
// (paused, idle, hidden, fullscreen app); 30 fps in battery saver.
let lowPower = false;
let lastFrame = 0;
function tick(now) {
  requestAnimationFrame(tick);
  const still = settings.paused || body.classList.contains("music-paused") || !hasContent ||
    body.classList.contains("idle") || body.classList.contains("fullscreen");
  const gap = still && !settings.moveMode && !interactive ? 250 : lowPower ? 33 : 0;
  if (now - lastFrame < gap) return;
  lastFrame = now;
  render();
  reportHitRect();
}

document.addEventListener("mousedown", (e) => {
  if (!settings.moveMode || e.button !== 0 || e.target.closest("button")) return;
  invoke("start_drag").catch(() => {});
});
$("#lock").addEventListener("click", () => invoke("lock_window").catch(() => {}));
document.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && settings.moveMode) invoke("lock_window").catch(() => {});
});

// ---------- Ctrl + hover toolbar ----------
let interactive = false;
const call = (cmd, args) => invoke(cmd, args).catch(() => {});
const setFont = (d) => call("set_settings", { patch: { fontScale: Math.round(Math.min(3, Math.max(0.5, (settings.fontScale || 1) + d)) * 100) / 100 } });
const ACTIONS = {
  earlier: () => call("nudge_offset", { delta: -0.25 }),
  later: () => call("nudge_offset", { delta: 0.25 }),
  tap: () => call("tap_sync"),
  next: () => call("next_candidate"),
  smaller: () => setFont(-0.1),
  bigger: () => setFont(0.1),
  layout: () => call("set_settings", { patch: { layout: settings.layout === "stage" ? "classic" : "stage" } }),
  move: () => call("set_move_mode", { on: true }),
  settings: () => call("open_settings"),
};
$("#tools").addEventListener("click", (e) => {
  const b = e.target.closest("button[data-act]");
  if (b) ACTIONS[b.dataset.act]?.();
});
// Ctrl + scroll over the lyrics changes the text size (and stops WebView zoom).
let wheelAcc = 0, wheelTimer = null;
document.addEventListener("wheel", (e) => {
  if (!e.ctrlKey) return;
  e.preventDefault();
  if (!interactive && !settings.moveMode) return;
  wheelAcc += e.deltaY < 0 ? 0.05 : -0.05;
  clearTimeout(wheelTimer);
  wheelTimer = setTimeout(() => { setFont(wheelAcc); wheelAcc = 0; }, 90);
}, { passive: false });
document.addEventListener("contextmenu", (e) => e.preventDefault());

(async () => {
  await listen("track", (e) => {
    const changed = !track || track.id !== e.payload.id;
    if (changed || e.payload.playing) idleSince = Date.now();
    track = e.payload;
    if (changed) { classic.reset(); applyArt(); }
  });
  await listen("lyrics", (e) => onLyrics(e.payload));
  await listen("settings", (e) => applySettings(e.payload));
  await listen("art", (e) => { art = e.payload; applyArt(); });
  await listen("toast", (e) => setStatus(String(e.payload || ""), 1800));
  await listen("google_pause", (e) => setStatus(R.googlePauseText(e.payload), 6000));
  await listen("azure_problem", (e) => { if (e.payload) setStatus(e.payload, 6000); });
  await listen("hover", (e) => body.classList.toggle("hovered", !!e.payload));
  await listen("fullscreen", (e) => body.classList.toggle("fullscreen", !!e.payload));
  await listen("low_power", (e) => { lowPower = !!e.payload; body.classList.toggle("low-power", lowPower); });
  invoke("power_state").then((p) => { lowPower = !!p?.low; body.classList.toggle("low-power", lowPower); }).catch(() => {});
  await listen("backdrop_luma", (e) => { luma = Number(e.payload); applyOutline(); });
  await listen("interactive", (e) => {
    interactive = !!e.payload;
    body.classList.toggle("interactive", interactive);
    if (interactive) body.classList.remove("hovered");
  });

  try {
    const snap = await invoke("get_snapshot");
    track = snap.track;
    art = snap.art;
    applySettings(snap.settings);
    onLyrics(snap.lyrics);
    applyArt();
  } catch (_) {}
  requestAnimationFrame(tick);
})();
