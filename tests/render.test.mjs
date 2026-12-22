// Renderer tests (Node's built-in runner): node --test tests/
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const ctx = { window: {}, document: {} };
vm.createContext(ctx);
vm.runInContext(readFileSync(new URL("../ui/lyrics-render.js", import.meta.url), "utf8"), ctx);
const R = ctx.window.LirikoRender;

const lyr = {
  synced: true,
  lang: "ja",
  lines: [
    { t: 1, text: "夜明けまで歌おう", words: null },
    { t: 5, text: "Hold the night a little longer", words: null },
    { t: 20, text: "", words: null },
    { t: 30, text: "end", words: [{ t: 30, text: "en" }, { t: 30.5, text: "d" }] },
  ],
};

test("lineIndex picks the line playing now (with a small lead)", () => {
  assert.equal(R.lineIndex(lyr, 0), -1);
  assert.equal(R.lineIndex(lyr, 0.8), 0);
  assert.equal(R.lineIndex(lyr, 6), 1);
  assert.equal(R.lineIndex(lyr, 100), 3);
});

test("syllable counts", () => {
  assert.equal(R.sylCount("きって", "ja"), 3);
  assert.equal(R.sylCount("しょうがない", "ja"), 5);
  assert.equal(R.sylCount("time", "en"), 1);
  assert.equal(R.sylCount("beautiful", "en"), 3);
  assert.equal(R.sylCount("사랑해요", "ko"), 4);
  assert.equal(R.sylCount("Привет мир", "ru"), 3);
});

test("spread tokens are in order and stay inside the line", () => {
  const toks = R.tokensFor(lyr, 1);
  assert.ok(toks.length >= 5);
  for (let i = 1; i < toks.length; i++) assert.ok(toks[i].t >= toks[i - 1].t);
  for (const t of toks) assert.ok(t.t >= 5 && t.end > t.t && t.end <= 20);
});

test("English words in a Japanese song are not counted as romaji", () => {
  assert.equal(R.sylCount("little", "ja"), 2);
  assert.equal(R.sylCount("kitte", "ja"), 3);
  assert.equal(R.sylCount("konnichiwa", "ja"), 5);
});

test("real word timings are used as given", () => {
  const toks = R.tokensFor(lyr, 3);
  assert.deepEqual(toks.map((t) => [t.text, t.t]), [["en", 30], ["d", 30.5]]);
});

test("long instrumental gap is detected", () => {
  const g = R.gapAt(lyr, 12, 1);
  assert.ok(g && g.left > 0);
});

test("Google pause message shows the time, then goes away", () => {
  const now = new Date(2026, 0, 1, 21, 0).getTime();
  const text = R.googlePauseText(now + 5 * 60000, now);
  assert.match(text, /^Google Translate refused\. Next try after \d\d.05.*\.$/);
  assert.equal(R.googlePauseText(now, now), "");
  assert.equal(R.googlePauseText(null, now), "");
});
