// Shared lyric renderer: used by the overlay (app.js) and the settings preview.
// lyr = { synced: bool, lines: [{ t, text, roman, trans, words: [{t, text}] | null }] }
(function () {
  document.documentElement?.classList.toggle("linux", navigator.userAgent.includes("Linux")); // see lyrics.css
  const LEAD = 0.25;      // show a line slightly early
  const GAP_DOTS = 5;     // seconds of silence before a line that earns countdown dots

  function lineIndex(lyr, e, duration) {
    const L = lyr.lines || [];
    if (!L.length) return -1;
    if (!lyr.synced) {
      if (!(duration > 0)) return 0;
      return Math.min(L.length - 1, Math.floor((e / duration) * L.length));
    }
    let lo = 0, hi = L.length - 1, ans = -1;
    while (lo <= hi) {
      const mid = (lo + hi) >> 1;
      if (L[mid].t <= e + LEAD) { ans = mid; lo = mid + 1; } else hi = mid - 1;
    }
    return ans;
  }

  function nextNonEmpty(lyr, i) {
    const L = lyr.lines || [];
    for (let k = i + 1; k < L.length; k++) if (L[k].text) return L[k];
    return null;
  }

  // What to show for a line: original script, or Latin letters first when asked.
  function view(line, o) {
    if (!line) return { text: "", sub: "", words: null, latin: false };
    if (o.latinFirst && line.roman) {
      return { text: line.roman, sub: o.romanize ? line.text || "" : "", words: null, latin: true };
    }
    return { text: line.text || "", sub: o.romanize ? line.roman || "" : "", words: line.words, latin: false };
  }

  // ---------- syllable counting (for spreading the fill when there are no word timings) ----------
  const SMALL_KANA = /[ゃゅょぁぃぅぇぉゎャュョァィゥェォヮ]/;
  const KANA = /[぀-ヿ]/;
  const HAN = /[㐀-鿿豈-﫿]/;
  const HANGUL = /[가-힯]/;
  const LETTER = /\p{L}/u;
  const VOWEL = /[aeiouyàáâãäåæèéêëìíîïòóôõöøùúûüýÿāēīōūǎěǐǒǔǖǘǚǜ]/i;

  // Rough sung length of a piece of text, in syllables (mora for Japanese).
  function sylCount(str, lang) {
    const ja = lang === "ja" || KANA.test(str);
    let n = 0;
    let latin = "";
    const flush = () => { if (latin) { n += latinSyl(latin, lang); latin = ""; } };
    for (const ch of str) {
      if (KANA.test(ch)) { flush(); n += SMALL_KANA.test(ch) ? 0 : 1; }        // っ and ー count: they are held
      else if (HAN.test(ch)) { flush(); n += ja ? 1.7 : 1; }                  // kanji average ~1.7 mora
      else if (HANGUL.test(ch)) { flush(); n += 1; }
      else if (/[a-zÀ-ɏ]/i.test(ch)) latin += ch;
      else if (/\d/.test(ch)) { flush(); n += 1; }
      else if (/[аеёиоуыэюяіїєαεηιουωάέήίόύώ]/i.test(ch)) { flush(); n += 1; } // Cyrillic/Greek vowels
      else if (/[\u0400-\u04ff\u0370-\u03ff]/.test(ch)) flush();             // their consonants: no beat
      else if (LETTER.test(ch)) { flush(); n += 0.6; }                        // other scripts: per letter
      else flush();
    }
    flush();
    return n;
  }

  // A word that can be Hepburn romaji (kimi, yurete, kitte, shinjitsu). English words
  // in Japanese songs (little, longer) fail this and are counted the English way.
  const ROMAJI = /^(?:(?:ky|gy|sh|ch|ny|hy|by|py|my|ry|ts|[kgsztdnhbpmyrwfj])?[aeiouāīūēō]|n|[kstpgcdbhfmrzj](?=[kstpgcdbhfmrzj]))+$/i;

  // Latin word: romaji counts every vowel (and syllabic n); other languages count vowel groups.
  function latinSyl(w, lang) {
    const s = w.toLowerCase();
    if (lang === "ja" && ROMAJI.test(s)) {
      let n = 0;
      for (let i = 0; i < s.length; i++) {
        const c = s[i];
        if (VOWEL.test(c) && c !== "y") n++;
        else if (c === "n" && !VOWEL.test(s[i + 1] || "")) n++;               // ん
        else if (c === s[i + 1] && !VOWEL.test(c) && c !== "n") n++;          // っ (kitte)
      }
      return Math.max(1, n);
    }
    const groups = s.match(/[aeiouyàáâãäåæèéêëìíîïòóôõöøùúûüýÿāēīōūǎěǐǒǔǖǘǚǜ]+/g) || [];
    let n = groups.length;
    if (n > 1 && /[^aeiouy]e$/.test(s) && !/le$/.test(s)) n--;                // silent final e (time, love)
    return Math.max(1, n);
  }

  // Split text without spaces into sung units: small kana stay with the kana before them.
  function units(text) {
    return text.match(/.[ゃゅょぁぃぅぇぉゎャュョァィゥェォヮ]*/gsu) || [];
  }

  // Word tokens with start/end times. Real timings when present, otherwise spread over the line.
  function tokensFor(lyr, i, v) {
    const L = lyr.lines;
    const line = L[i];
    v = v || { text: line.text, words: line.words };
    const text = v.text || "";
    if (!text) return [];
    const nextT = i + 1 < L.length ? L[i + 1].t : line.t + 5;
    let toks;
    if (v.words && v.words.length) {
      toks = v.words.map((w) => ({ text: w.text, t: w.t }));
    } else {
      const parts = /\s/.test(text.trim()) ? text.match(/\S+\s*/g) : units(text);
      const weights = parts.map((p) => sylCount(p, lyr.lang));
      const total = weights.reduce((n, w) => n + w, 0) || 1;
      const span = Math.max(0.6, Math.min(nextT - line.t - 0.25, total * 0.26));
      let acc = 0;
      toks = parts.map((p, k) => {
        const t = line.t + (span * acc) / total;
        acc += weights[k];
        return { text: p, t };
      });
      toks.push({ text: "", t: line.t + span }); // end marker
    }
    for (let k = 0; k < toks.length; k++) {
      const nx = toks[k + 1];
      toks[k].end = nx ? nx.t : Math.min(nextT, toks[k].t + Math.max(0.35, toks[k].text.trim().length * 0.12));
      if (toks[k].end - toks[k].t < 0.08) toks[k].end = toks[k].t + 0.08;
    }
    return toks.filter((x) => x.text);
  }

  function fillSpans(container, toks) {
    container.textContent = "";
    return toks.map((tk) => {
      const s = document.createElement("span");
      s.className = "w";
      s.textContent = tk.text;
      container.appendChild(s);
      return { el: s, t: tk.t, end: tk.end, p: -1 };
    });
  }

  function paint(tokens, e, force) {
    for (const tk of tokens) {
      const p = force != null ? force : Math.max(0, Math.min(1, (e - tk.t) / (tk.end - tk.t)));
      const q = Math.round(p * 100) / 100;
      if (q !== tk.p) { tk.p = q; tk.el.style.setProperty("--p", q); }
    }
  }

  // Rough end of a sung line, to spot long instrumental breaks.
  function lineEnd(line) {
    if (line.words && line.words.length) return line.words[line.words.length - 1].t + 0.8;
    const n = sylCount(line.text || "");
    return line.t + Math.max(1.5, Math.min(6, n * 0.26 + 0.8));
  }

  // Break info: { p: 0..1, left: seconds } when we are inside a long gap, else null.
  function gapAt(lyr, e, idx, minGap = 6) {
    if (!lyr.synced) return null;
    const L = lyr.lines || [];
    let k = idx + 1;
    while (k < L.length && !L[k].text) k++;
    const nx = L[k];
    if (!nx) return null;
    const start = idx >= 0 ? lineEnd(L[idx]) : 0;
    if (nx.t - start < minGap || e < start) return null;
    return { p: Math.max(0, Math.min(1, (e - start) / (nx.t - start))), left: nx.t - e };
  }

  // Source kind for the badge: real word timings / line timings / plain text.
  function syncKind(lyr) {
    if (!lyr || !lyr.lines || !lyr.lines.length) return "";
    if (lyr.lines.some((l) => l.words && l.words.length)) return "word-synced";
    return lyr.synced ? "synced" : "plain";
  }

  // ---------- classic: current line + next line ----------
  class Classic {
    constructor(els) { this.els = els; this.key = ""; this.tokens = []; this.shown = ""; }
    reset() { this.key = ""; }

    // Old line slides up and fades while the new one comes in.
    ghost() {
      const cur = this.els.line;
      if (!cur || !cur.parentNode || !this.shown) return;
      const g = cur.cloneNode(true);
      g.removeAttribute("id");
      g.classList.remove("enter");
      g.classList.add("leaving");
      g.style.left = `${cur.offsetLeft}px`;
      g.style.top = `${cur.offsetTop}px`;
      g.style.width = `${cur.offsetWidth}px`;
      cur.parentNode.appendChild(g);
      setTimeout(() => g.remove(), 360);
    }

    render(lyr, e, idx, o) {
      const { text: tEl, roman: rEl, trans: trEl, next: nEl, gap: gEl } = this.els;
      let text = "", roman = "", trans = "", next = "", cv = null;
      if (o.placeholder) {
        text = o.placeholder[0]; next = o.placeholder[1] || "";
      } else if (idx < 0) {
        next = view(nextNonEmpty(lyr, -1), o).text;
      } else {
        const line = lyr.lines[idx];
        cv = view(line, o);
        text = cv.text || (lyr.synced ? "♪" : "");
        roman = cv.sub;
        if (o.translate) trans = line.trans || "";
        next = view(nextNonEmpty(lyr, idx), o).text;
      }
      const karaoke = o.karaoke && lyr.synced && idx >= 0 && !o.placeholder && cv && cv.text;
      const key = `${idx}\u0000${text}\u0000${roman}\u0000${trans}\u0000${karaoke ? 1 : 0}`;
      if (key !== this.key) {
        const lineChanged = this.key.split("\u0000")[0] !== String(idx);
        if (lineChanged && o.animate !== false && text !== this.shown) this.ghost();
        this.key = key;
        this.shown = text;
        if (karaoke) this.tokens = fillSpans(tEl, tokensFor(lyr, idx, cv));
        else { this.tokens = []; tEl.textContent = text; }
        rEl.textContent = roman;
        rEl.classList.toggle("orig", !!(cv && cv.latin));
        trEl.textContent = trans;
        if (lineChanged && o.onLineChange && text) o.onLineChange();
      }
      if (this.tokens.length) paint(this.tokens, e);
      if (nEl.textContent !== next) nEl.textContent = next;

      // instrumental break: progress bar toward the next line
      if (gEl) {
        const gap = o.placeholder ? null : gapAt(lyr, e, idx);
        gEl.hidden = !gap;
        if (gap) {
          gEl.style.setProperty("--g", gap.p.toFixed(3));
          const s = Math.ceil(gap.left);
          const label = s > 0 ? `${s}s` : "";
          if (gEl.dataset.left !== label) { gEl.dataset.left = label; }
        }
        this.els.line?.classList.toggle("resting", !!gap && idx >= 0);
      }
      return !!(text || next);
    }
  }

  // ---------- karaoke stage: scrolling column ----------
  const ANCHOR = { top: 0.2, middle: 0.5, bottom: 0.66 };
  const FADE = [1, 0.55, 0.32, 0.18, 0.1];

  class Stage {
    constructor(stageEl, colEl) {
      this.stage = stageEl; this.col = colEl;
      this.src = null; this.buildKey = ""; this.lines = []; this.idx = -99; this.layoutKey = "";
      window.addEventListener("resize", () => { this.layoutKey = ""; });
    }
    reset() { this.buildKey = ""; }

    build(lyr, o) {
      this.col.textContent = "";
      this.lines = (lyr.lines || []).map((line, i) => {
        const el = document.createElement("div");
        el.className = "kline";
        let dots = null;
        const prevT = i > 0 ? lyr.lines[i - 1].t : 0;
        if (lyr.synced && line.text && line.t - prevT >= GAP_DOTS) {
          dots = document.createElement("div");
          dots.className = "dots";
          dots.hidden = true;
          for (let k = 0; k < 3; k++) dots.appendChild(document.createElement("i"));
          el.appendChild(dots);
        }
        const tx = document.createElement("div"); tx.className = "text";
        const rm = document.createElement("div"); rm.className = "roman";
        const tr = document.createElement("div"); tr.className = "trans";
        let tokens = [];
        const v = view(line, o);
        if (o.karaoke && lyr.synced && v.text) tokens = fillSpans(tx, tokensFor(lyr, i, v));
        else tx.textContent = v.text || (lyr.synced ? "♪" : "");
        rm.textContent = v.sub;
        rm.classList.toggle("orig", v.latin);
        tr.textContent = o.translate ? line.trans || "" : "";
        el.append(tx, rm, tr);
        this.col.appendChild(el);
        return { el, tokens, dots, t: line.t };
      });
      this.idx = -99;
      this.layoutKey = "";
    }

    render(lyr, e, idx, o) {
      const key = [o.karaoke, o.romanize, o.translate, o.latinFirst, (lyr.lines || []).length].join("|");
      if (this.src !== lyr || this.buildKey !== key) {
        this.src = lyr; this.buildKey = key;
        this.build(lyr, o);
      }
      if (!this.lines.length) return false;

      const layoutKey = `${idx}|${o.valign}|${o.stageLines}|${this.stage.clientHeight}`;
      if (layoutKey !== this.layoutKey) {
        this.layoutKey = layoutKey;
        const half = Math.max(1, Math.floor((o.stageLines || 5) / 2));
        const focus = Math.max(idx, 0);
        this.lines.forEach((ln, j) => {
          const d = idx < 0 ? j + 1 : j - idx;
          const step = Math.round((Math.abs(d) * 2) / Math.max(1, half));
          let op = Math.abs(d) > half + (d > 0 ? 1 : 0) ? 0 : FADE[Math.min(step, FADE.length - 1)];
          if (d < 0) op *= 0.8;
          ln.el.style.opacity = op;
          ln.el.classList.toggle("now", d === 0);
          if (ln.tokens.length && idx !== this.idx) paint(ln.tokens, 0, d < 0 ? 1 : d > 0 ? 0 : null);
        });
        const target = this.lines[focus].el;
        const anchor = this.stage.clientHeight * (ANCHOR[o.valign] ?? ANCHOR.bottom);
        const y = anchor - (target.offsetTop + target.offsetHeight / 2);
        this.col.style.transform = `translateY(${Math.round(y)}px)`;
        if (idx !== this.idx && o.onLineChange) o.onLineChange();
        this.idx = idx;
      }

      const cur = this.lines[idx];
      if (cur && cur.tokens.length) paint(cur.tokens, e);

      // countdown dots on the upcoming line after a long gap
      const up = this.lines[idx + 1];
      for (const ln of [this.lines[idx], up]) {
        if (!ln || !ln.dots) continue;
        const left = ln.t - e;
        const show = ln === up && left > 0 && left <= 3.2;
        ln.dots.hidden = !show;
        if (show) {
          const n = Math.ceil(left);
          [...ln.dots.children].forEach((d, k) => d.classList.toggle("off", k >= n));
        }
      }
      return true;
    }
  }

  // ---------- album art accent ----------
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
  
  function pickAccent(url, fallback) {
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
          if (best.w < 3) return resolve(fallback);
          const h = Math.round((best.h / best.w) * 360);
          const s = Math.round(Math.min(95, Math.max(55, (best.s / best.w) * 110)));
          resolve(`hsl(${h} ${s}% 72%)`);
        } catch (_) { resolve(fallback); }
      };
      img.onerror = () => resolve(fallback);
      if (/^https?:/.test(url)) img.crossOrigin = "anonymous"; // Spotify cover URLs on macOS
      img.src = url;
    });
  }

  // ---------- theme frame (background + border around the lyrics) ----------
  // Sets data-frame / data-frame-fit and --f-* variables on `el`; lyrics.css draws it.
  const col = (c, fallback) => (c === "accent" ? "var(--accent)" : /^#[0-9a-f]{3,8}$/i.test(c || "") ? c : fallback);
  const mix = (c, pct) => `color-mix(in srgb, ${c} ${Math.round(pct)}%, transparent)`;
  function applyFrame(el, s, artUrl, scale = 1) {
    const kind = s.frame || "none";
    const bw0 = Number(s.borderWidth) || 0;
    const bw = bw0 > 0 ? Math.max(1, Math.round(bw0 * scale)) : 0;
    const on = kind !== "none" || bw > 0;
    el.classList.toggle("framed", on);
    el.dataset.frame = kind;
    el.dataset.frameFit = s.frameFit === "window" ? "window" : "lyrics";
    const st = el.style;
    const op = Math.max(0, Math.min(1, s.frameOpacity ?? 0.7)) * 100;
    el.classList.toggle("frame-dense", on && ["solid", "gradient", "art"].includes(kind) && op >= 50);
    if (!on) return;
    const c1 = col(s.frameColor, "#0b0e15");
    const c2 = col(s.frameColor2, "#3a1d5c");
    let bg = "none";
    if (kind === "solid") bg = mix(c1, op);
    else if (kind === "gradient") bg = `linear-gradient(135deg, ${mix(c1, op)}, ${mix(c2, op)})`;
    else if (kind === "glass") bg = `linear-gradient(160deg, rgba(255,255,255,${(0.16 * op / 100).toFixed(3)}), rgba(255,255,255,${(0.03 * op / 100).toFixed(3)}) 60%), ${mix(c1, op * 0.6)}`;
    else if (kind === "art") bg = mix(c1, op * 0.55);
    st.setProperty("--f-bg", bg);
    st.setProperty("--f-art", kind === "art" && artUrl ? `url("${artUrl}")` : "none");
    st.setProperty("--f-art-op", kind === "art" && artUrl ? String(Math.max(0.15, op / 100)) : "0");
    const bc = col(s.borderColor, "var(--accent)");
    st.setProperty("--f-bw", `${bw}px`);
    st.setProperty("--f-bs", s.borderStyle || "solid");
    st.setProperty("--f-bc", bc);
    st.setProperty("--f-r", `${Number(s.frameRadius ?? 14) * scale}px`);
    st.setProperty("--f-pad", `${Number(s.framePadding ?? 14) * scale}px`);
    const shadows = [];
    if (s.borderGlow) shadows.push(`0 0 ${8 + bw * 3}px ${mix(bc, 75)}`, `inset 0 0 ${6 + bw * 2}px ${mix(bc, 35)}`);
    if (s.frameShadow) shadows.push("0 10px 28px rgba(0,0,0,.45)");
    if (kind === "glass") shadows.push("inset 0 1px 0 rgba(255,255,255,.18)");
    st.setProperty("--f-shadow", shadows.join(", ") || "none");
  }

  // Google refused: shown over the lyrics and in Settings. "" once the pause is over.
  function googlePauseText(untilMs, nowMs = Date.now()) {
    if (!(untilMs > nowMs)) return "";
    const at = new Date(untilMs).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    return `Google Translate refused. Next try after ${at}.`;
  }

  // The lookup failed. Liriko keeps trying, so this is not "no lyrics found".
  const TRYING_TEXT = "Can't reach the lyrics services. Trying again by itself.";

  window.LirikoRender = { lineIndex, nextNonEmpty, tokensFor, gapAt, syncKind, Classic, Stage, pickAccent, applyFrame, sylCount, googlePauseText, TRYING_TEXT };
})();
