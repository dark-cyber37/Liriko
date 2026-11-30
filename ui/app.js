// Liriko overlay: draws the current lyric line from data pushed by the Rust side.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const LEAD = 0.25;           // show a line slightly early, feels more in sync
const DEFAULT_ACCENT = "#9ecbff";

let track = null;
let lyr = { status: "idle", lines: [], offset: 0 };
let settings = {};
let art = null;              // { trackId, url }
let accent = DEFAULT_ACCENT;
let shownKey = "";
let tokens = [];             // karaoke spans for the current line: { el, t }
let statusTimer = null;

const $ = (s) => document.querySelector(s);
const cur = { text: $("#cur .text"), roman: $("#cur .roman"), trans: $("#cur .trans") };
const nextText = $("#next .text");
const statusEl = $("#status");
const box = $("#box");
const card = $("#card");
const cover = $("#cover");
const mTitle = $("#m-title");
const mArtist = $("#m-artist");

// ---------- timing ----------
function elapsed() {
  if (!track) return 0;
  let e = track.elapsedSec;
  if (track.playing) e += (Date.now() - track.sampledAtMs) / 1000;
  if (track.durationSec > 0) e = Math.min(e, track.durationSec);
  return e - (lyr.offset || 0);
}

function lineIndex(e) {
  const L = lyr.lines || [];
  if (!L.length) return -1;
  if (!lyr.synced) {
    if (!track || !(track.durationSec > 0)) return 0;
    return Math.min(L.length - 1, Math.floor((e / track.durationSec) * L.length));
  }
  let lo = 0, hi = L.length - 1, ans = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (L[mid].t <= e + LEAD) { ans = mid; lo = mid + 1; } else hi = mid - 1;
  }
  return ans;
}

function nextNonEmpty(i) {
  const L = lyr.lines || [];
  for (let k = i + 1; k < L.length; k++) if (L[k].text) return L[k];
  return null;
}

// ---------- karaoke ----------
// Real word timings when the source has them, otherwise spread evenly over the line.
function karaokeTokens(i) {
  const L = lyr.lines;
  const line = L[i];
  if (line.words && line.words.length) return line.words.map((w) => ({ text: w.text, t: w.t }));
  const text = line.text || "";
  if (!text) return [];
  const parts = /\s/.test(text.trim()) ? text.match(/\S+\s*/g) : Array.from(text);
  const nextT = i + 1 < L.length ? L[i + 1].t : line.t + 5;
  const total = parts.reduce((n, p) => n + p.trim().length, 0) || 1;
  const span = Math.max(0.6, Math.min(nextT - line.t - 0.25, total * 0.18));
  let acc = 0;
  return parts.map((p) => {
    const t = line.t + (span * acc) / total;
    acc += p.trim().length;
    return { text: p, t };
  });
}

function setLineText(i, text) {
  tokens = [];
  const useKaraoke = settings.karaoke && lyr.synced && i >= 0 && lyr.lines[i].text;
  if (!useKaraoke) {
    cur.text.textContent = text;
    return;
  }
  cur.text.textContent = "";
  for (const tk of karaokeTokens(i)) {
    const span = document.createElement("span");
    span.className = "w";
    span.textContent = tk.text;
    cur.text.appendChild(span);
    tokens.push({ el: span, t: tk.t });
  }
}

function updateKaraoke(e) {
  for (const tk of tokens) {
    const sung = tk.t <= e + 0.05;
    if (tk.el.classList.contains("sung") !== sung) tk.el.classList.toggle("sung", sung);
  }
}

// ---------- status / toast ----------
function setStatus(text, fadeAfterMs) {
  clearTimeout(statusTimer);
  statusEl.classList.remove("fade");
  statusEl.textContent = text || "";
  if (text && fadeAfterMs) statusTimer = setTimeout(() => statusEl.classList.add("fade"), fadeAfterMs);
}

function songLabel() {
  if (!track) return "";
  return track.artist ? `${track.title} — ${track.artist}` : track.title;
}

// ---------- render ----------
function render() {
  const sameSong = track && lyr.trackId === track.id;
  const e = elapsed();
  let idx = -2, text = "", roman = "", trans = "", next = "";

  if (settings.moveMode && (!sameSong || !lyr.lines?.length)) {
    text = "Liriko lyrics appear here";
    next = "next line";
  } else if (sameSong && lyr.status === "ok") {
    idx = lineIndex(e);
    if (idx < 0) {
      next = nextNonEmpty(-1)?.text || "";
    } else {
      const line = lyr.lines[idx];
      text = line.text || (lyr.synced ? "♪" : "");
      if (settings.romanize) roman = line.roman || "";
      if (settings.translate) trans = line.trans || "";
      next = nextNonEmpty(idx)?.text || "";
    }
  }

  const key = `${idx}\u0000${text}\u0000${roman}\u0000${trans}\u0000${settings.karaoke ? 1 : 0}`;
  if (key !== shownKey) {
    shownKey = key;
    setLineText(idx, text);
    cur.roman.textContent = roman;
    cur.trans.textContent = trans;
    const el = $("#cur");
    el.classList.remove("enter");
    void el.offsetWidth; // restart animation
    if (text) el.classList.add("enter");
  }
  if (tokens.length) updateKaraoke(e);
  if (nextText.textContent !== next) nextText.textContent = next;

  const title = track ? track.title : "";
  const artist = track ? track.artist : "";
  if (mTitle.textContent !== title) mTitle.textContent = title;
  if (mArtist.textContent !== artist) mArtist.textContent = artist;
}

// ---------- album art colors ----------
function rgbToHsl(r, g, b) {
  r /= 255; g /= 255; b /= 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  let h = 0, s = 0;
  const l = (max + min) / 2;
  if (max !== min) {
    const d = max - min;
    s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
    if (max === r) h = (g - b) / d + (g < b ? 6 : 0);
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h /= 6;
  }
  return [h, s, l];
}

function pickAccent(url) {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const c = document.createElement("canvas");
        c.width = c.height = 32;
        const ctx = c.getContext("2d", { willReadFrequently: true });
        ctx.drawImage(img, 0, 0, 32, 32);
        const d = ctx.getImageData(0, 0, 32, 32).data;
        const buckets = Array.from({ length: 12 }, () => ({ w: 0, h: 0, s: 0 }));
        for (let i = 0; i < d.length; i += 4) {
          const [h, s, l] = rgbToHsl(d[i], d[i + 1], d[i + 2]);
          const w = s * (1 - Math.min(1, Math.abs(l - 0.5) * 1.8));
          if (w <= 0.05) continue;
          const b = buckets[Math.floor(h * 12) % 12];
          b.w += w; b.h += h * w; b.s += s * w;
        }
        const best = buckets.reduce((a, b) => (b.w > a.w ? b : a));
        if (best.w < 3) return resolve(DEFAULT_ACCENT);
        const h = Math.round((best.h / best.w) * 360);
        const s = Math.round(Math.min(95, Math.max(55, (best.s / best.w) * 110)));
        resolve(`hsl(${h} ${s}% 74%)`);
      } catch (_) {
        resolve(DEFAULT_ACCENT);
      }
    };
    img.onerror = () => resolve(DEFAULT_ACCENT);
    img.src = url;
  });
}

async function applyArt() {
  const url = art && track && art.trackId === track.id ? art.url : "";
  if (url) cover.src = url; else cover.removeAttribute("src");
  accent = settings.artColors && url ? await pickAccent(url) : DEFAULT_ACCENT;
  document.documentElement.style.setProperty("--accent", accent);
}

// ---------- events ----------
function onLyrics(p) {
  const prevStatus = lyr.status, prevTrack = lyr.trackId, prevIdx = lyr.candidateIndex;
  lyr = p || { status: "idle", lines: [], offset: 0 };
  shownKey = "";
  if (!track || lyr.trackId !== track.id) return;
  const fresh = prevTrack !== lyr.trackId || prevStatus !== lyr.status || prevIdx !== lyr.candidateIndex;
  if (!fresh) return; // enrichment / offset update: no status message
  if (lyr.status === "loading") setStatus(`Searching lyrics · ${songLabel()}`);
  else if (lyr.status === "none") setStatus(`No lyrics found · ${songLabel()}`, 5000);
  else if (lyr.status === "ok") {
    const extra = lyr.candidateCount > 1 ? ` (${lyr.candidateIndex + 1}/${lyr.candidateCount})` : "";
    setStatus(settings.miniMode ? "" : `${songLabel()}${extra}`, 3500);
  }
}

function applySettings(s) {
  const prevArtColors = settings.artColors;
  settings = s || {};
  const root = document.documentElement.style;
  root.setProperty("--fs", settings.fontScale || 1);
  root.setProperty("--ol", settings.outline ?? 1);
  root.setProperty("--main", settings.textColor || "#ffffff");
  document.body.classList.toggle("move", !!settings.moveMode);
  document.body.classList.toggle("paused", !!settings.paused);
  document.body.classList.toggle("mini", !!settings.miniMode);
  document.body.classList.toggle("no-next", settings.showNext === false);
  if (settings.moveMode) document.body.classList.remove("hovered");
  if (prevArtColors !== settings.artColors) applyArt();
  shownKey = "";
}

// Tell Rust where the lyrics are, so "hide on hover" only reacts to the text itself.
let lastRect = "";
function reportHitRect() {
  const el = settings.miniMode ? card : box;
  const r = el.getBoundingClientRect();
  const has = settings.miniMode || cur.text.textContent || nextText.textContent || statusEl.textContent;
  const v = has && !settings.paused ? [r.left, r.top, r.width, r.height].map(Math.round) : [0, 0, 0, 0];
  const k = v.join(",");
  if (k !== lastRect) {
    lastRect = k;
    invoke("set_hit_rect", { x: v[0], y: v[1], w: v[2], h: v[3] }).catch(() => {});
  }
}

function tick() {
  render();
  reportHitRect();
  requestAnimationFrame(tick);
}

document.addEventListener("mousedown", (e) => {
  if (!settings.moveMode || e.button !== 0 || e.target.closest("button")) return;
  invoke("start_drag").catch(() => {});
});
$("#lock").addEventListener("click", () => invoke("lock_window").catch(() => {}));
document.addEventListener("contextmenu", (e) => e.preventDefault());

(async () => {
  await listen("track", (e) => {
    const changed = !track || track.id !== e.payload.id;
    track = e.payload;
    if (changed) { shownKey = ""; applyArt(); }
  });
  await listen("lyrics", (e) => onLyrics(e.payload));
  await listen("settings", (e) => applySettings(e.payload));
  await listen("art", (e) => { art = e.payload; applyArt(); });
  await listen("toast", (e) => setStatus(String(e.payload || ""), 1800));
  await listen("hover", (e) => document.body.classList.toggle("hovered", !!e.payload));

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
