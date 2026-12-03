const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const R = window.LirikoRender;
const DEFAULT_ACCENT = "#6cffd4";

let settings = {};
let track = null;
let art = null;
let lyrics = null;

const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];
const patch = (p) => invoke("set_settings", { patch: p }).catch((e) => console.error(e));

// ---------- tabs ----------
for (const tab of $$(".tabs button")) {
  tab.addEventListener("click", () => {
    for (const t of $$(".tabs button")) t.setAttribute("aria-selected", String(t === tab));
    for (const p of $$(".panel")) p.hidden = p.dataset.panel !== tab.dataset.tab;
  });
}

// ---------- bindings ----------
function fmt(el, v) {
  if (el.dataset.fmt === "pct") return `${Math.round(v * 100)}%`;
  if (el.dataset.fmt === "x") return `${Number(v).toFixed(1)}×`;
  return String(v);
}

function fill(s) {
  settings = s || {};
  for (const seg of $$(".seg[data-key]")) {
    const v = String(settings[seg.dataset.key]);
    for (const b of seg.querySelectorAll("button[value]")) b.setAttribute("aria-pressed", String(b.value.toLowerCase() === v.toLowerCase()));
  }
  for (const el of $$("input[data-key]")) {
    const v = settings[el.dataset.key];
    if (el.type === "checkbox") el.checked = !!v;
    else if (document.activeElement !== el) el.value = v ?? "";
  }
  for (const out of $$("output[data-for]")) out.textContent = fmt(out, settings[out.dataset.for]);
  for (const row of $$("[data-show-if]")) {
    const [k, v] = row.dataset.showIf.split("=");
    row.hidden = String(settings[k]) !== v;
  }
  renderChips();
  renderPresets();
  renderHotkeys();
  applyPreviewStyle();
  if (!guideChecked) { guideChecked = true; if (!settings.onboarded) openGuide(); }
}

for (const seg of $$(".seg[data-key]")) {
  seg.addEventListener("click", (e) => {
    const b = e.target.closest("button[value]");
    if (!b) return;
    const v = seg.dataset.type === "number" ? Number(b.value) : b.value;
    patch({ [seg.dataset.key]: v });
  });
}
for (const el of $$("input[data-key]")) {
  const k = el.dataset.key;
  const send = () => {
    const v = el.type === "checkbox" ? el.checked : el.type === "range" ? Number(el.value) : el.value;
    const out = $(`output[data-for="${k}"]`);
    if (out) out.textContent = fmt(out, v);
    settings[k] = v;
    applyPreviewStyle();
    patch({ [k]: v });
  };
  el.addEventListener(el.type === "range" || el.type === "color" ? "input" : "change", send);
}

// ---------- language chips ----------
function renderChips() {
  const box = $("#chips");
  for (const c of box.querySelectorAll(".chip")) c.remove();
  for (const code of settings.excludedLangs || []) {
    const chip = document.createElement("span");
    chip.className = "chip";
    chip.textContent = code;
    const x = document.createElement("button");
    x.textContent = "×";
    x.setAttribute("aria-label", `Translate ${code} again`);
    x.addEventListener("click", () => patch({ excludedLangs: (settings.excludedLangs || []).filter((c) => c !== code) }));
    chip.appendChild(x);
    box.insertBefore(chip, $("#chip-in"));
  }
}
$("#chip-in").addEventListener("keydown", (e) => {
  if (e.key !== "Enter") return;
  const code = e.target.value.trim().toLowerCase().replace(/[^a-z-]/g, "");
  e.target.value = "";
  if (code && !(settings.excludedLangs || []).includes(code)) patch({ excludedLangs: [...(settings.excludedLangs || []), code] });
});

// ---------- saved looks ----------
const LOOK_KEYS = ["layout", "stageLines", "align", "valign", "font", "fontScale", "outline", "textColor",
  "karaoke", "artColors", "showNext", "spacious", "backdrop", "latinFirst"];

function presetButtons(box, withDelete) {
  box.textContent = "";
  (settings.presets || []).forEach((p, i) => {
    const wrap = document.createElement("span");
    wrap.className = "preset";
    const apply = document.createElement("button");
    apply.className = "apply";
    apply.textContent = p.name;
    apply.addEventListener("click", () => invoke("apply_preset_cmd", { index: i }));
    wrap.appendChild(apply);
    if (withDelete) {
      const del = document.createElement("button");
      del.className = "del";
      del.textContent = "×";
      del.setAttribute("aria-label", `Delete look ${p.name}`);
      del.addEventListener("click", () => patch({ presets: settings.presets.filter((_, k) => k !== i) }));
      wrap.appendChild(del);
    }
    box.appendChild(wrap);
  });
  if (!(settings.presets || []).length) box.textContent = "No saved looks yet.";
}
function renderPresets() {
  presetButtons($("#presets"), true);
  presetButtons($("#guide-presets"), false);
}
$("#save-look").addEventListener("submit", (e) => {
  e.preventDefault();
  const name = $("#look-name").value.trim() || `Look ${(settings.presets || []).length + 1}`;
  const look = {};
  for (const k of LOOK_KEYS) look[k] = settings[k];
  const others = (settings.presets || []).filter((p) => p.name.toLowerCase() !== name.toLowerCase());
  patch({ presets: [...others, { name, look }] });
  $("#look-name").value = "";
});

// ---------- lyrics search ----------
const fmtTime = (s) => (s > 0 ? `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}` : "");
$("#search").addEventListener("submit", async (e) => {
  e.preventDefault();
  const artist = $("#q-artist").value, title = $("#q-title").value;
  const box = $("#results");
  if (!title.trim()) { box.innerHTML = '<div class="msg">Type the song title first.</div>'; return; }
  box.innerHTML = '<div class="msg">Searching LRCLib and Musixmatch…</div>';
  let hits = [];
  try { hits = await invoke("search_lyrics", { artist, title }); }
  catch (err) { box.innerHTML = ""; const m = document.createElement("div"); m.className = "msg"; m.textContent = `Search failed: ${err}`; box.appendChild(m); return; }
  box.textContent = "";
  if (!hits.length) { box.innerHTML = '<div class="msg">Nothing found. Try the title only, or the original-language title.</div>'; return; }
  for (const h of hits) {
    const row = document.createElement("div");
    row.className = "hit";
    const t1 = document.createElement("div"); t1.className = "t"; t1.textContent = h.label;
    const m = document.createElement("div"); m.className = "m";
    const k = document.createElement("span"); k.className = `kind ${h.kind}`; k.textContent = h.kind;
    m.append(k, `${h.provider === "musixmatch" ? "Musixmatch" : "LRCLib"}${h.duration ? `, ${fmtTime(h.duration)}` : ""}`);
    const p = document.createElement("div"); p.className = "p"; p.textContent = h.preview;
    const use = document.createElement("button"); use.className = "primary use"; use.textContent = "Use";
    use.addEventListener("click", async () => {
      try { await invoke("use_search_result", { index: h.index }); use.textContent = "Using"; use.disabled = true; }
      catch (err) { use.textContent = "Play the song first"; }
    });
    row.append(t1, use, m, p);
    box.appendChild(row);
  }
});
function prefillSearch() {
  if (!track) return;
  if (document.activeElement !== $("#q-artist")) $("#q-artist").value = track.artist || "";
  if (document.activeElement !== $("#q-title")) $("#q-title").value = track.title || "";
  $("#results").textContent = "";
}

// ---------- editable shortcuts ----------
const HK_LABELS = {
  toggle: "Show or hide lyrics", stage: "Classic or karaoke stage", align: "Change alignment",
  mini: "Mini player", unlock: "Unlock or lock the window", next: "Next lyrics match",
  tap: "Tap sync", earlier: "Lyrics earlier", later: "Lyrics later", reset_offset: "Reset timing",
};
const HK_DEFAULTS = {
  tap: "Ctrl+Alt+T", stage: "Ctrl+Alt+K", align: "Ctrl+Alt+A", toggle: "Ctrl+Alt+L", unlock: "Ctrl+Alt+U",
  mini: "Ctrl+Alt+M", next: "Ctrl+Alt+N", earlier: "Ctrl+Alt+Left", later: "Ctrl+Alt+Right", reset_offset: "Ctrl+Alt+0",
};
const ARROWS = { Left: "←", Right: "→", Up: "↑", Down: "↓" };
const pretty = (s) => (s ? s.split("+").map((p) => ARROWS[p] || p).join(" + ") : "Off");
let recording = null;

function renderHotkeys() {
  const box = $("#hk-list");
  const map = settings.hotkeys || {};
  box.textContent = "";
  for (const action of Object.keys(HK_LABELS)) {
    const row = document.createElement("div"); row.className = "hk-row";
    const label = document.createElement("span"); label.textContent = HK_LABELS[action];
    const key = document.createElement("button"); key.className = "hk-key"; key.dataset.action = action;
    key.textContent = recording === action ? "Press keys…" : pretty(map[action]);
    key.classList.toggle("off", !map[action]);
    key.classList.toggle("rec", recording === action);
    key.addEventListener("click", () => { recording = action; renderHotkeys(); key.focus(); });
    row.append(label, key);
    box.appendChild(row);
  }
}

function keyName(code) {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return code.slice(5);
  if (code.startsWith("Arrow")) return code.slice(5);
  return code; // F1..F24, Space, Comma, Numpad0, ...
}

window.addEventListener("keydown", (e) => {
  if (!recording) return;
  e.preventDefault(); e.stopPropagation();
  const action = recording;
  if (e.key === "Escape") { recording = null; renderHotkeys(); return; }
  if (e.key === "Backspace" || e.key === "Delete") { recording = null; saveHotkey(action, ""); return; }
  if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) return; // wait for the real key
  const mods = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  const k = keyName(e.code);
  if (!mods.length && !/^F\d+$/.test(k)) { showProblems(["Use at least one of Ctrl, Alt, Shift or Win with the key."]); return; }
  recording = null;
  saveHotkey(action, [...mods, k].join("+"));
}, true);

function saveHotkey(action, keys) {
  const map = { ...(settings.hotkeys || {}) };
  const clash = keys && Object.entries(map).find(([a, k]) => a !== action && (k || "").toLowerCase() === keys.toLowerCase());
  if (clash) {
    showProblems([`${pretty(keys)} is already used for "${HK_LABELS[clash[0]]}".`]);
    renderHotkeys();
    return;
  }
  map[action] = keys;
  showProblems([]);
  patch({ hotkeys: map });
}
function showProblems(list) {
  const el = $("#hk-problems");
  el.hidden = !list.length;
  el.textContent = list.join(" ");
}
$("#hk-reset").addEventListener("click", () => { showProblems([]); patch({ hotkeys: { ...HK_DEFAULTS } }); });

// ---------- first-run guide ----------
let guideChecked = false;
let guideStep = 1;
function showStep(n) {
  guideStep = n;
  for (const s of $$(".guide-card section")) s.hidden = Number(s.dataset.step) !== n;
  $$(".guide-steps li").forEach((li, i) => li.classList.toggle("on", i < n));
  $(`.guide-card section[data-step="${n}"] .primary`)?.focus();
}
function openGuide() { $("#guide").hidden = false; showStep(1); }
function closeGuide() { $("#guide").hidden = true; patch({ onboarded: true }); }
$("#guide").addEventListener("click", (e) => {
  const b = e.target.closest("[data-g]");
  if (!b) return;
  const g = b.dataset.g;
  if (g === "next") showStep(Math.min(3, guideStep + 1));
  else if (g === "back") showStep(Math.max(1, guideStep - 1));
  else if (g === "unlock") invoke("set_move_mode", { on: true });
  else if (g === "done") closeGuide();
});
$("#guide").addEventListener("keydown", (e) => { if (e.key === "Escape") closeGuide(); });
$("#guide-again").addEventListener("click", openGuide);

// ---------- actions ----------
for (const b of $$("[data-offset]")) b.addEventListener("click", () => invoke("nudge_offset", { delta: Number(b.dataset.offset) }));
for (const b of $$("[data-preset]")) b.addEventListener("click", () => invoke("move_preset", { preset: b.dataset.preset }));
$("#next").addEventListener("click", () => invoke("next_candidate"));
$("#tap").addEventListener("click", () => invoke("tap_sync"));
$("#unlock").addEventListener("click", () => invoke("set_move_mode", { on: true }));

function showLyricsInfo(l) {
  lyrics = l;
  const v = Number(l?.offset || 0);
  $("#offset").textContent = `${v > 0 ? "+" : v < 0 ? "−" : ""}${Math.abs(v).toFixed(2)} s`;
  const src = $("#source");
  if (!l || l.status === "idle") src.textContent = "Nothing loaded yet";
  else if (l.status === "loading") src.textContent = "Looking for lyrics…";
  else if (l.status === "none") src.textContent = "No lyrics found for this song";
  else {
    const name = l.provider === "musixmatch" ? "Musixmatch" : "LRCLib";
    const of = l.candidateCount > 1 ? `, match ${l.candidateIndex + 1} of ${l.candidateCount}` : "";
    src.textContent = `${name} (${R.syncKind(l)})${of}: ${l.label}`;
  }
  $("#next").disabled = !(l && l.candidateCount > 1);
}

function showTrack() {
  $("#now-title").textContent = track ? track.title : "Nothing playing";
  $("#now-sub").textContent = track ? track.artist || "Unknown artist" : "Play a song anywhere on your PC";
}

async function showArt() {
  const url = art && track && art.trackId === track.id ? art.url : "";
  const img = $("#now-art");
  if (url) img.src = url; else img.removeAttribute("src");
  const accent = settings.artColors && url ? await R.pickAccent(url, DEFAULT_ACCENT) : DEFAULT_ACCENT;
  document.documentElement.style.setProperty("--accent", accent);
}

// ---------- live preview ----------
// Original sample lines (Japanese, so romanization and translation show too).
const SAMPLE = {
  synced: true,
  lines: [
    { t: 0.4, text: "夜明けまで歌おう", roman: "yoake made utaou", trans: "Let's sing until dawn",
      words: [{ t: 0.4, text: "夜明け" }, { t: 1.2, text: "まで" }, { t: 1.7, text: "歌おう" }] },
    { t: 3.4, text: "街の灯りが揺れている", roman: "machi no akari ga yurete iru", trans: "The city lights are swaying",
      words: [{ t: 3.4, text: "街の" }, { t: 4.0, text: "灯りが" }, { t: 4.8, text: "揺れて" }, { t: 5.5, text: "いる" }] },
    { t: 6.6, text: "君の声が聞こえる", roman: "kimi no koe ga kikoeru", trans: "I can hear your voice",
      words: [{ t: 6.6, text: "君の" }, { t: 7.2, text: "声が" }, { t: 7.8, text: "聞こえる" }] },
    { t: 9.4, text: "もう一度だけ", roman: "mou ichido dake", trans: "Just one more time",
      words: [{ t: 9.4, text: "もう" }, { t: 9.9, text: "一度" }, { t: 10.5, text: "だけ" }] },
  ],
};
const LOOP = 12.4;

const pvWin = $("#pv-win");
const pvClassic = new R.Classic({
  line: $("#pv-cur"), text: $("#pv-cur .text"), roman: $("#pv-cur .roman"), trans: $("#pv-cur .trans"),
  next: $("#pv-next .text"), gap: $("#pv-gap"),
});
const pvStage = new R.Stage($("#pv-stage"), $("#pv-col"));

function applyPreviewStyle() {
  pvWin.dataset.align = settings.align || "center";
  pvWin.dataset.valign = settings.valign || "bottom";
  pvWin.dataset.font = settings.font || "bahnschrift";
  pvWin.dataset.layout = settings.layout || "classic";
  pvWin.classList.toggle("no-next", settings.showNext === false);
  pvWin.classList.toggle("spacious", !!settings.spacious);
  pvWin.classList.toggle("backdrop", !!settings.backdrop);
  pvWin.style.setProperty("--fs", (settings.fontScale || 1) * 0.62);
  pvWin.style.setProperty("--ol", settings.outline ?? 1);
  pvWin.style.setProperty("--main", settings.textColor || "#ffffff");
  pvClassic.reset();
  pvStage.reset();
}

const reduceMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
const pvTag = $("#pv-tag");

// Real lyrics of the song playing now, when we have them; otherwise the sample.
function liveLyrics() {
  return track && lyrics && lyrics.status === "ok" && lyrics.trackId === track.id && lyrics.lines?.length ? lyrics : null;
}
function liveElapsed() {
  let e = track.elapsedSec;
  if (track.playing) e += (Date.now() - track.sampledAtMs) / 1000;
  if (track.durationSec > 0) e = Math.min(e, track.durationSec);
  return e - (lyrics.offset || 0);
}

let lastSrc = null;
function tick(now) {
  const live = liveLyrics();
  const src = live || SAMPLE;
  if (src !== lastSrc) {
    lastSrc = src;
    pvClassic.reset(); pvStage.reset();
    pvTag.textContent = live ? "Live: your song" : "Sample lyrics";
    pvTag.classList.toggle("live", !!live);
  }
  const e = live ? liveElapsed() : reduceMotion ? 1.9 : (now / 1000) % LOOP;
  const idx = R.lineIndex(src, e, track?.durationSec);
  const o = {
    karaoke: !!settings.karaoke, romanize: !!settings.romanize, translate: !!settings.translate,
    valign: settings.valign || "bottom", stageLines: settings.stageLines || 5,
    latinFirst: !!settings.latinFirst,
  };
  if (settings.layout === "stage") pvStage.render(src, e, idx, o);
  else pvClassic.render(src, e, idx, o);
  requestAnimationFrame(tick);
}

// ---------- start ----------
(async () => {
  await listen("settings", (e) => { fill(e.payload); showArt(); });
  await listen("lyrics", (e) => showLyricsInfo(e.payload));
  await listen("track", (e) => { const changed = track?.id !== e.payload.id; track = e.payload; if (changed) { showTrack(); showArt(); prefillSearch(); } });
  await listen("hotkey_problems", (e) => showProblems(e.payload || []));
  await listen("art", (e) => { art = e.payload; showArt(); });

  const snap = await invoke("get_snapshot");
  track = snap.track; art = snap.art;
  fill(snap.settings);
  showTrack();
  showArt();
  showLyricsInfo(snap.lyrics);
  prefillSearch();
  invoke("hotkey_problems").then(showProblems).catch(() => {});

  // hide options that only exist on Windows
  const os = await invoke("platform").catch(() => "windows");
  document.documentElement.dataset.os = os;
  for (const el of $$("[data-os]")) if (el.dataset.os !== os) el.remove();
  if (os === "macos") {
    for (const el of $$(".note")) el.textContent = el.textContent.replace("Win", "Cmd");
  }

  // version + release channel, bottom of the sidebar
  invoke("app_info").then((i) => {
    const names = { stable: "Stable", beta: "Beta", dev: "Dev build", local: "Local build" };
    const el = $("#about");
    el.textContent = "";
    const v = document.createElement("strong"); v.textContent = `Liriko ${i.version}`;
    const ch = document.createElement("span"); ch.className = `ch ${i.channel}`;
    ch.textContent = (names[i.channel] || i.channel) + (i.build && i.channel !== "stable" ? ` #${i.build}` : "");
    el.append(v, ch);
  }).catch(() => {});

  const mons = await invoke("list_monitors");
  const box = $("#monitors");
  if (!mons.length) box.textContent = "Only one screen found";
  mons.forEach((name, i) => {
    const b = document.createElement("button");
    b.textContent = name;
    b.addEventListener("click", () => invoke("move_monitor", { index: i }));
    box.appendChild(b);
  });
  requestAnimationFrame(tick);
})();
