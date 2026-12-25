// Tests for the UI code (Node's built-in runner): node --test tests/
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

test("a failed lookup says it tries again, in the overlay and in Settings", () => {
  const cut = (file, from, to) => {
    const code = readFileSync(new URL(`../ui/${file}`, import.meta.url), "utf8");
    return code.slice(code.indexOf(from), code.indexOf(to));
  };
  // overlay
  const shown = [];
  const app = vm.createContext({
    R, track: { id: "s", title: "Song" }, lyr: {}, settings: {}, classic: { reset() {} },
    songLabel: () => "Song", sourceLabel: () => "LRCLib", setStatus: (text) => shown.push(text),
  });
  vm.runInContext(cut("app.js", "function onLyrics", "function applySettings"), app);
  for (const status of ["trying", "none", "trying", "ok"]) app.onLyrics({ trackId: "s", status, candidateIndex: 0, lines: [] });
  const trying = "Can't reach the lyrics services. Trying again by itself.";
  assert.deepEqual(shown, [trying, "No lyrics found for Song", trying, "Song (LRCLib)"]);
  // Settings
  const els = {};
  const page = vm.createContext({ R, lyrics: null, $: (id) => (els[id] ??= {}), sourceText: () => "LRCLib" });
  vm.runInContext(cut("settings.js", "function showLyricsInfo", "function showTrack"), page);
  const text = (status) => { page.showLyricsInfo({ status, label: "Song" }); return els["#source"].textContent; };
  assert.deepEqual(["trying", "none", "ok"].map(text), [trying, "No lyrics found for this song", "LRCLib: Song"]);
});

// ---------- Settings: the Azure key row ----------
// Runs that part of settings.js against a pretend page and pretend answers from Liriko.
const settingsJs = readFileSync(new URL("../ui/settings.js", import.meta.url), "utf8");
const azureCode = settingsJs.slice(settingsJs.indexOf("// ---------- Azure key"), settingsJs.indexOf("// ---------- Japanese dictionary"));
const KEY = "madeupkey00000000000000000000000";
const tidy = (v) => JSON.parse(JSON.stringify(v)); // objects from the vm have another prototype
const tick = () => new Promise((r) => setTimeout(r));

async function azurePage(state) {
  const els = {}, body = {}, doc = { activeElement: body, body };
  const $ = (id) => (els[id] ??= {
    id, value: "", textContent: "", hidden: false, disabled: false, on: {}, classes: new Set(), attrs: {},
    classList: { toggle: (c, on) => els[id].classes[on ? "add" : "delete"](c) },
    setAttribute: (k, v) => { els[id].attrs[k] = v; },
    addEventListener: (type, fn) => { els[id].on[type] = fn; },
    contains: (el) => el !== body,
    focus: () => { doc.activeElement = els[id]; },
  });
  const app = { saved: false, region: "", problem: null, ...state };
  const page = {
    $, app, settings: { azure: true }, calls: [],
    answer: { azure_state: () => ({ ...app }) },
    focus: () => doc.activeElement.id,
    fire: async (id, type = "click", e = {}) => { $(id).on[type]({ preventDefault() {}, stopPropagation() {}, ...e }); await tick(); },
    // which of the row's parts are on screen
    parts: () => ["#azure-form", "#azure-cancel", "#azure-saved", "#azure-ask"].filter((id) => !$(id).hidden).join(" "),
  };
  const invoke = async (cmd, args) => { page.calls.push([cmd, args]); return page.answer[cmd](args); };
  const c = vm.createContext({ $, invoke, settings: page.settings, document: doc });
  vm.runInContext(azureCode, c);
  page.refresh = () => c.showAzure();
  page.step = c.azureStep;
  page.text = c.azureText;
  await page.refresh();
  return page;
}

test("Azure key row: which of the five states is shown", async () => {
  const { step, text } = await azurePage();
  const none = { saved: false, region: "", problem: null }, saved = { ...none, saved: true, region: "southeastasia" }, bad = { ...saved, problem: "No." };
  assert.equal(step(none, null), "new");
  assert.equal(step(none, "remove"), "new");
  assert.equal(step(saved, null), "saved");
  assert.equal(step(bad, null), "problem");
  for (const a of [saved, bad]) for (const doing of ["change", "remove"]) assert.equal(step(a, doing), doing);
  assert.equal(text("saved", saved, null).text, "Key saved. Region: southeastasia");
  assert.equal(text("saved", { ...saved, region: "" }, null).text, "Key saved. Region: global");
  assert.deepEqual(tidy(text("problem", bad, null)), { text: "No.", bad: true });
  // the answer to a save stays until Azure has other news
  const msg = { text: "Saved. The key works.", problem: null };
  assert.equal(text("saved", saved, msg).text, msg.text);
  assert.equal(text("problem", bad, msg).text, "No.");
});

test("Azure key row: the parts on screen in each state", async () => {
  assert.equal((await azurePage()).parts(), "#azure-form");
  const p = await azurePage({ saved: true });
  assert.equal(p.parts(), "#azure-saved");
  await p.fire("#azure-change");
  assert.equal(p.parts(), "#azure-form #azure-cancel");
  await p.fire("#azure-cancel");
  await p.fire("#azure-remove");
  assert.equal(p.parts(), "#azure-ask");
  const bad = await azurePage({ saved: true, problem: "No." });
  assert.equal(bad.parts(), "#azure-saved");
  assert.equal(bad.$("#azure-text").textContent, "No.");
  assert.ok(bad.$("#azure-text").classes.has("alert"));
  assert.equal(bad.$("#azure-live").textContent, "No.");
});

test("Azure key row: a refresh doesn't close the open form or clear it", async () => {
  const p = await azurePage({ saved: true, region: "southeastasia" });
  await p.fire("#azure-change");
  assert.equal(p.focus(), "#azure-key");
  assert.equal(p.$("#azure-region").value, "southeastasia");
  p.$("#azure-key").value = "half a k";
  p.$("#azure-region").value = "westeu";
  await p.refresh();
  p.app.problem = "No.";
  await p.refresh();
  assert.equal(p.parts(), "#azure-form #azure-cancel");
  assert.deepEqual([p.$("#azure-key").value, p.$("#azure-region").value], ["half a k", "westeu"]);
  // the first key, not saved yet, is safe too
  const first = await azurePage();
  first.$("#azure-key").value = "half a k";
  first.$("#azure-region").value = "westeu";
  await first.refresh();
  assert.deepEqual([first.$("#azure-key").value, first.$("#azure-region").value], ["half a k", "westeu"]);
});

test("Azure key row: Cancel, Esc and turning Azure off clear the key box", async () => {
  const p = await azurePage({ saved: true });
  const ways = [() => p.fire("#azure-cancel"), () => p.fire("#azure-row", "keydown", { key: "Escape" })];
  for (const way of ways) {
    await p.fire("#azure-change");
    p.$("#azure-key").value = KEY;
    await way();
    assert.deepEqual([p.parts(), p.$("#azure-key").value, p.focus()], ["#azure-saved", "", "#azure-change"]);
  }
  await p.fire("#azure-change");
  p.$("#azure-key").value = KEY;
  p.settings.azure = false;
  await p.refresh();
  p.settings.azure = true;
  await p.refresh();
  assert.deepEqual([p.parts(), p.$("#azure-key").value], ["#azure-saved", ""]);
});

test("Azure key row: saving shows the answer, a failed save keeps what was typed", async () => {
  const p = await azurePage({ saved: true });
  await p.fire("#azure-change");
  p.$("#azure-key").value = KEY;
  p.$("#azure-region").value = "westeurope";
  p.answer.azure_save = () => { throw "Azure didn't accept the key."; };
  await p.fire("#azure-form", "submit");
  assert.equal(p.parts(), "#azure-form #azure-cancel");
  assert.equal(p.$("#azure-text").textContent, "Azure didn't accept the key.");
  assert.equal(p.$("#azure-live").textContent, "Azure didn't accept the key.");
  assert.deepEqual([p.$("#azure-key").value, p.$("#azure-region").value], [KEY, "westeurope"]);

  let done;
  p.answer.azure_save = () => new Promise((r) => { done = r; });
  await p.fire("#azure-form", "submit");
  assert.ok(p.$("#azure-save").disabled);
  await p.refresh(); // news while Azure is being asked
  assert.equal(p.parts(), "#azure-form #azure-cancel");
  p.app.region = "westeurope";
  done("Saved, but not checked: no connection to Azure.");
  await tick();
  assert.deepEqual([p.parts(), p.$("#azure-key").value, p.focus()], ["#azure-saved", "", "#azure-change"]);
  assert.equal(p.$("#azure-text").textContent, "Saved, but not checked: no connection to Azure.");
  assert.ok(!p.$("#azure-text").classes.has("alert"));
  assert.deepEqual(tidy(p.calls.findLast(([c]) => c === "azure_save")[1]), { key: KEY, region: "westeurope" });
});

test("Azure key row: Remove asks once, and only Remove key removes", async () => {
  const p = await azurePage({ saved: true });
  p.answer.azure_remove = () => { p.app.saved = false; };
  await p.fire("#azure-remove");
  assert.equal(p.focus(), "#azure-keep");
  await p.fire("#azure-keep");
  assert.deepEqual([p.parts(), p.focus()], ["#azure-saved", "#azure-remove"]);
  assert.ok(!p.calls.some(([c]) => c === "azure_remove"));
  await p.fire("#azure-remove");
  await p.fire("#azure-remove-yes");
  assert.deepEqual([p.parts(), p.focus()], ["#azure-form", "#azure-key"]);
  assert.equal(p.settings.azure, true);
});

test("Azure key row: a slow old answer doesn't replace a newer one", async () => {
  const p = await azurePage({ saved: true });
  let late;
  p.answer.azure_state = () => new Promise((r) => { late = r; });
  const old = p.refresh();
  p.answer.azure_state = () => ({ saved: true, region: "", problem: "No." });
  await p.refresh();
  late({ saved: true, region: "", problem: null });
  await old;
  assert.equal(p.$("#azure-text").textContent, "No.");
});

// ---------- Settings: the Japanese dictionary ----------
test("a failed dictionary download or removal says why", async () => {
  const code = settingsJs.slice(settingsJs.indexOf("// ---------- Japanese dictionary"), settingsJs.indexOf('listen("dict_progress"'));
  const els = {};
  const $ = (id) => (els[id] ??= { dataset: {}, classList: { add() {}, remove() {} }, addEventListener(_, fn) { this.click = fn; } });
  let source = "none", fails = true;
  const invoke = async (cmd) => {
    if (cmd === "dict_status") return { source, sizeMb: 15 };
    if (fails) throw "It didn't work.";
  };
  const page = vm.createContext({ $, invoke, setTimeout });
  vm.runInContext(code, page);
  const press = async () => { await $("#dict-btn").click(); await tick(); return $("#dict-note").textContent; };
  page.showDict();
  await tick();
  assert.equal(await press(), "It didn't work.");
  assert.equal($("#dict-btn").textContent, "Download");
  fails = false;
  assert.match(await press(), /One-time download/, "the next try clears it");
  source = "downloaded";
  page.showDict();
  await tick();
  fails = true;
  assert.equal(await press(), "It didn't work.");
  assert.equal($("#dict-btn").textContent, "Remove");
});

// ---------- overlay: the message line ----------
test("a faded message leaves no text behind, and a new one is not cut short", () => {
  const code = readFileSync(new URL("../ui/app.js", import.meta.url), "utf8");
  const statusEl = { textContent: "", classList: { on: new Set(), add(c) { this.on.add(c); }, remove(c) { this.on.delete(c); } } };
  let waiting = null;
  const page = vm.createContext({
    statusEl, statusTimer: 0,
    setTimeout: (fn) => { waiting = fn; return 1; }, clearTimeout: () => { waiting = null; },
  });
  vm.runInContext(code.slice(code.indexOf("function setStatus"), code.indexOf("function songLabel")), page);
  const next = () => { const fn = waiting; waiting = null; fn(); };
  page.setStatus("No lyrics found", 5000);
  next();
  assert.ok(statusEl.classList.on.has("fade"));
  assert.equal(statusEl.textContent, "No lyrics found", "still there while it fades");
  page.setStatus("Looking for lyrics"); // a new song during the fade
  assert.equal(waiting, null);
  assert.deepEqual([statusEl.textContent, statusEl.classList.on.size], ["Looking for lyrics", 0]);
  page.setStatus("No lyrics found", 5000);
  next();
  next();
  assert.equal(statusEl.textContent, "");
});

// ---------- Settings: a row's text belongs to its switch ----------
test("the text of a settings row works its switch, not the reset button", () => {
  const code = settingsJs.slice(settingsJs.indexOf("// reset-to-default buttons"), settingsJs.indexOf("// ---------- language chips"));
  const row = (tagName, key) => ({
    tagName, dataset: { keyRow: key }, lbl: { after() {} },
    input: { id: "", attrs: {}, setAttribute(k, v) { this.attrs[k] = v; } },
  });
  const rows = [row("LABEL", "spacious"), row("DIV", "font")];
  vm.runInContext(code, vm.createContext({
    $$: () => rows, $: (sel, r) => (sel === ".lbl" ? r.lbl : r.input), icon: () => "", patch() {}, defaults: {},
    document: { createElement: () => ({ setAttribute() {}, addEventListener() {} }) },
  }));
  const [on, plain] = rows;
  assert.ok(on.input.id && on.htmlFor === on.input.id, "the label points at the switch");
  assert.ok(on.lbl.id && on.input.attrs["aria-labelledby"] === on.lbl.id, "and names it");
  assert.equal(plain.htmlFor, undefined);
});

// ---------- Settings: re-rendering hotkeys keeps keyboard focus ----------
test("re-rendering hotkeys keeps focus on the active shortcut button", () => {
  const code = settingsJs.slice(settingsJs.indexOf("let recording = null;"), settingsJs.indexOf("function keyName"));
  let focused = null;
  const makeEl = (tag) => {
    const el = {
      tag, className: "", dataset: {}, children: [],
      classList: { toggle() {}, add() {}, contains(c) { return el.className.split(" ").includes(c); } },
      append(...xs) { this.children.push(...xs); },
      appendChild(x) { this.children.push(x); },
      after(x) { this._after = x; },
      addEventListener() {},
      focus() { focused = this; doc.activeElement = this; },
      contains(target) {
        if (target === this) return true;
        return this.children.some((c) => c && c.contains && c.contains(target)) || (this._after && this._after.contains(target));
      },
      set textContent(v) { if (v === "") this.children = []; this._t = v; },
      get textContent() { return this._t || ""; },
    };
    return el;
  };
  const box = makeEl("div");
  const doc = { activeElement: null, createElement: makeEl };
  const findAll = (root, pred, out = []) => {
    for (const c of root.children) {
      if (pred(c)) out.push(c);
      if (c._after && pred(c._after)) out.push(c._after);
      findAll(c, pred, out);
    }
    return out;
  };
  const ctx = vm.createContext({
    document: doc,
    $: (sel, root = box) => {
      if (sel === "#hk-list") return box;
      const m = sel.match(/^button\.([a-z-]+)\[data-action="([^"]+)"\]$/);
      if (m) return findAll(root, (el) => el.tag === "button" && el.className === m[1] && el.dataset.action === m[2])[0] || null;
      return null;
    },
    $$: () => [],
    HK_LABELS: { toggle: "Show or hide lyrics", next: "Next match" },
    pretty: (s) => s || "Off",
    icon: () => "",
    settings: { hotkeys: { toggle: "Ctrl+Alt+L", next: "Ctrl+Alt+N" } },
    defaults: { hotkeys: { toggle: "Ctrl+Alt+L", next: "Ctrl+Alt+N" } },
    saveHotkey() {},
  });
  vm.runInContext(code, ctx);
  ctx.renderHotkeys();
  const nextBtn = findAll(box, (el) => el.dataset.action === "next")[0];
  nextBtn.focus();
  ctx.renderHotkeys();
  assert.equal(focused.dataset.action, "next", "focus stays on the same shortcut after re-render");
  assert.notEqual(focused, nextBtn, "points to the newly rendered button");
});
