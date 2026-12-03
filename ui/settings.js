const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const R = window.LirikoRender;
const DEFAULT_ACCENT = "#8fd3ff";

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
  applyPreviewStyle();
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
  await listen("track", (e) => { const changed = track?.id !== e.payload.id; track = e.payload; if (changed) { showTrack(); showArt(); } });
  await listen("art", (e) => { art = e.payload; showArt(); });

  const snap = await invoke("get_snapshot");
  track = snap.track; art = snap.art;
  fill(snap.settings);
  showTrack();
  showArt();
  showLyricsInfo(snap.lyrics);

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
