// Liriko settings window (Fluent 2 style).
const { invoke } = window.__TAURI__.core;

// Errors go into Liriko's local log (Settings > Window > Copy report). Nothing is sent.
addEventListener("error", (e) => invoke("log_error", { message: `${e.message} (${(e.filename || "").split("/").pop()}:${e.lineno})` }).catch(() => {}));
addEventListener("securitypolicyviolation", (e) => invoke("log_error", { message: `CSP blocked ${e.effectiveDirective}: ${e.blockedURI || "inline"}` }).catch(() => {}));
addEventListener("unhandledrejection", (e) => invoke("log_error", { message: `Unhandled: ${e.reason && (e.reason.stack || e.reason)}` }).catch(() => {}));
const { listen } = window.__TAURI__.event;
const R = window.LirikoRender;
const DEFAULT_ACCENT = "#6cffd4";

let settings = {};
let defaults = {};
let track = null;
let art = null;
let lyrics = null;
let currentTab = "look";

const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const patch = (p) => invoke("set_settings", { patch: p }).catch((e) => console.error(e));
const icon = (id, cls = "ic") => `<svg class="${cls}"><use href="#i-${id}"/></svg>`;

// ---------- navigation ----------
function showTab(name) {
  currentTab = name;
  for (const t of $$(".navlist button")) {
    const on = t.dataset.tab === name;
    t.setAttribute("aria-selected", String(on));
    t.tabIndex = on ? 0 : -1; // one Tab stop for the whole list; arrows move inside it
  }
  if (!$("#find").value.trim()) for (const p of $$(".page")) p.hidden = p.dataset.panel !== name;
  $("#main").scrollTop = 0;
}
// Screen readers: each tab names the page it shows (WAI-ARIA tabs pattern).
$(".navlist").setAttribute("aria-orientation", "vertical");
for (const t of $$(".navlist button")) {
  const page = $(`.page[data-panel="${t.dataset.tab}"]`);
  t.id = `tab-${t.dataset.tab}`;
  page.id = `panel-${t.dataset.tab}`;
  t.setAttribute("aria-controls", page.id);
  page.setAttribute("role", "tabpanel");
  page.setAttribute("aria-labelledby", t.id);
  t.tabIndex = t.getAttribute("aria-selected") === "true" ? 0 : -1;
  t.addEventListener("click", () => { clearSearch(); showTab(t.dataset.tab); });
}
// Arrow keys (either direction), Home and End move between tabs and open them.
$(".navlist").addEventListener("keydown", (e) => {
  const tabs = $$(".navlist button");
  const i = tabs.indexOf(document.activeElement);
  if (i < 0) return;
  const to = { ArrowDown: i + 1, ArrowRight: i + 1, ArrowUp: i - 1, ArrowLeft: i - 1, Home: 0, End: tabs.length - 1 }[e.key];
  if (to === undefined) return;
  e.preventDefault();
  const t = tabs[(to + tabs.length) % tabs.length];
  t.focus();
  t.click();
});

// ---------- find a setting ----------
function clearSearch() {
  if (!$("#find").value) return;
  $("#find").value = "";
  applySearch();
}
function clearMarks(root) {
  for (const m of $$("mark", root)) {
    const p = m.parentNode;
    if (!p) continue;
    p.replaceChild(document.createTextNode(m.textContent), m);
    p.normalize();
  }
}
function markMatches(root, q) {
  const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const nodes = [];
  for (let n; (n = w.nextNode()); ) nodes.push(n);
  for (const n of nodes) {
    const text = n.nodeValue || "";
    const low = text.toLowerCase();
    let i = low.indexOf(q);
    if (i < 0) continue;
    const frag = document.createDocumentFragment();
    let pos = 0;
    while (i >= 0) {
      if (i > pos) frag.append(text.slice(pos, i));
      const m = document.createElement("mark");
      m.textContent = text.slice(i, i + q.length);
      frag.append(m);
      pos = i + q.length;
      i = low.indexOf(q, pos);
    }
    if (pos < text.length) frag.append(text.slice(pos));
    n.parentNode.replaceChild(frag, n);
  }
}
function applySearch() {
  const q = $("#find").value.trim().toLowerCase();
  $(".nav").classList.toggle("searching", !!q);
  const pages = $$(".page");
  clearMarks($("#main"));
  if (!q) {
    for (const el of $$(".row, .card, .page h2")) el.classList.remove("filtered");
    for (const p of pages) p.hidden = p.dataset.panel !== currentTab;
    $("#noresults").hidden = true;
    applyShowIf();
    return;
  }
  let any = false;
  for (const page of pages) {
    let pageHit = false;
    for (const card of $$(".card", page)) {
      let cardHit = false;
      for (const row of $$(".row", card)) {
        const hit = row.textContent.toLowerCase().includes(q) && !row.hasAttribute("data-hidden-by-rule");
        row.classList.toggle("filtered", !hit);
        if (hit) {
          const lbl = $(".lbl", row);
          if (lbl) markMatches(lbl, q);
        }
        cardHit ||= hit;
      }
      card.classList.toggle("filtered", !cardHit);
      const h = card.previousElementSibling;
      if (h && h.tagName === "H2") h.classList.toggle("filtered", !cardHit);
      pageHit ||= cardHit;
    }
    page.hidden = !pageHit;
    any ||= pageHit;
  }
  $("#noresults").hidden = any;
}
$("#find").addEventListener("input", applySearch);
$("#find").addEventListener("keydown", (e) => { if (e.key === "Escape") clearSearch(); });
document.addEventListener("keydown", (e) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "f") { e.preventDefault(); $("#find").focus(); $("#find").select(); }
});

// ---------- Wayland: commands to bind in the system's keyboard settings ----------
function showWaylandKeys(cmd) {
  const box = $("#wayland-cmds");
  box.textContent = "";
  for (const [opt, what] of [["toggle", "Show / hide lyrics"], ["next", "Next lyrics match"], ["tap", "Tap sync"], ["unlock", "Unlock to move"], ["earlier", "Lyrics earlier"], ["later", "Lyrics later"], ["settings", "Open Settings"]]) {
    const label = document.createElement("span"); label.textContent = what;
    const code = document.createElement("code"); code.textContent = `${cmd} --${opt}`;
    box.append(label, code);
  }
  $("#wayland-keys").hidden = false;
  $("#hk-everywhere").hidden = true;
}

// ---------- quick toggles ----------
const QUICK = {
  show: { on: () => !settings.paused, flip: () => ({ paused: !settings.paused }) },
  stage: { on: () => settings.layout === "stage", flip: () => ({ layout: settings.layout === "stage" ? "classic" : "stage" }) },
  mini: { on: () => !!settings.miniMode, flip: () => ({ miniMode: !settings.miniMode }) },
  latin: { on: () => !!settings.latinFirst, flip: () => ({ latinFirst: !settings.latinFirst }) },
};
for (const b of $$(".qt")) b.addEventListener("click", () => patch(QUICK[b.dataset.quick].flip()));

// ---------- bindings ----------
function fmt(el, v) {
  if (el.dataset.fmt === "pct") return `${Math.round(v * 100)}%`;
  if (el.dataset.fmt === "x") return `${Number(v).toFixed(1)}×`;
  if (el.dataset.fmt === "px") return `${Math.round(v)} px`;
  return String(v);
}
function applyShowIf() {
  for (const row of $$("[data-show-if]")) {
    const m = row.dataset.showIf.match(/^([\w|]+)(!?=)(.*)$/); // "a|b=true": one of them is enough
    const vals = m[1].split("|").map((k) => String(settings[k]));
    const hide = !vals.some((v) => (v === m[3]) === (m[2] === "="));
    row.hidden = hide;
    row.toggleAttribute("data-hidden-by-rule", hide);
  }
}
const same = (a, b) => JSON.stringify(typeof a === "string" ? a.toLowerCase() : a) === JSON.stringify(typeof b === "string" ? b.toLowerCase() : b);

// ---------- Google pause ----------
let googlePauseEnd = 0, googlePauseTimer = null;
function showGooglePause(until = googlePauseEnd) {
  googlePauseEnd = until || 0;
  clearTimeout(googlePauseTimer);
  const text = settings.google ? R.googlePauseText(googlePauseEnd) : "";
  $("#google-pause").textContent = text;
  if (text) googlePauseTimer = setTimeout(showGooglePause, googlePauseEnd - Date.now() + 500);
}

// ---------- Azure key ----------
// The key goes to Liriko once and never comes back here: only "saved" and the region do.
const azureRow = $("#azure-row"), azureKey = $("#azure-key"), azureRegion = $("#azure-region");
let azure = { saved: false, region: "", problem: null }; // Liriko's last answer
let azureDoing = null;  // what the user is in the middle of: "change", "remove" or nothing
let azureBusy = false;  // waiting for a save or a removal
let azureMsg = null;    // answer to the last save or removal: { text, bad, problem }
let azureAsked = 0, azureGot = 0;

// LEARN(human): what the user is doing wins over news from Liriko, so a refresh never closes the form.
function azureStep(a, doing) {
  if (!a.saved) return "new";
  return doing || (a.problem ? "problem" : "saved");
}
function azureText(step, a, msg) {
  if (step === "remove") return { text: "Remove the key? You'll need to paste it again." };
  if (step === "new" || step === "change") return msg?.bad ? msg : { text: "" };
  if (msg && msg.problem === a.problem) return msg; // until Azure has other news
  return a.problem ? { text: a.problem, bad: true } : { text: `Key saved. Region: ${a.region || "global"}` };
}
const azureSay = (text) => { $("#azure-live").textContent = text; };

function drawAzure() {
  const step = azureStep(azure, azureDoing);
  const form = step === "new" || step === "change";
  const { text, bad } = azureText(step, azure, azureMsg);
  azureRow.classList.toggle("stack", form);
  $("#azure-note").hidden = !form;
  $("#azure-again").hidden = step !== "change";
  $("#azure-text").textContent = text;
  $("#azure-text").hidden = !text;
  $("#azure-text").classList.toggle("alert", !!bad);
  $("#azure-form").hidden = !form;
  $("#azure-cancel").hidden = step !== "change";
  $("#azure-saved").hidden = step !== "saved" && step !== "problem";
  $("#azure-ask").hidden = step !== "remove";
  azureKey.placeholder = step === "change" ? "New key" : "Key";
  azureKey.setAttribute("aria-label", step === "change" ? "New Azure key" : "Azure key");
  $("#azure-save").disabled = $("#azure-cancel").disabled = $("#azure-remove-yes").disabled = $("#azure-keep").disabled = azureBusy;
  $("#azure-save").textContent = azureBusy ? "Checking…" : "Save";
}
async function readAzure() {
  const n = ++azureAsked;
  const a = await invoke("azure_state").catch(() => null);
  if (a && n > azureGot) { azureGot = n; azure = a; } // a slow old answer never replaces a newer one
}
// Close the form or the question; whatever was typed is gone.
function closeAzure() {
  azureDoing = null;
  azureMsg = null;
  azureKey.value = "";
  azureRegion.value = "";
}
async function showAzure() {
  if (!settings.azure) closeAzure();
  const before = azure.problem;
  await readAzure();
  if (azureBusy) return; // the save or removal draws the row when it is done
  drawAzure();
  if (settings.azure && azure.problem !== before) azureSay(azure.problem || "");
}
function openAzure(doing, focus) {
  closeAzure();
  azureDoing = doing;
  if (doing === "change") azureRegion.value = azure.region;
  azureSay("");
  drawAzure();
  $(focus).focus();
}
// Don't pull the focus back when the user has already moved on to another setting.
function focusAzure(el) {
  const at = document.activeElement;
  if (!at || at === document.body || azureRow.contains(at)) el.focus();
}

$("#azure-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  if (azureBusy) return;
  azureBusy = true;
  azureMsg = null;
  drawAzure();
  azureSay("Checking…");
  try {
    const text = await invoke("azure_save", { key: azureKey.value, region: azureRegion.value });
    await readAzure();
    closeAzure();
    azureMsg = { text, problem: azure.problem };
    azureBusy = false;
    drawAzure();
    azureSay(text);
    focusAzure($("#azure-change"));
  } catch (err) {
    azureBusy = false;
    // Azure may have been turned off while waiting: then there is no form left to show this in.
    const open = settings.azure && (azureDoing === "change" || !azure.saved);
    if (open) azureMsg = { text: String(err), bad: true };
    drawAzure();
    azureSay(open ? String(err) : "");
    if (open) focusAzure(document.activeElement === azureRegion ? azureRegion : azureKey);
  }
});
$("#azure-change").addEventListener("click", () => openAzure("change", "#azure-key"));
$("#azure-remove").addEventListener("click", () => openAzure("remove", "#azure-keep"));
$("#azure-cancel").addEventListener("click", () => openAzure(null, "#azure-change"));
$("#azure-keep").addEventListener("click", () => openAzure(null, "#azure-remove"));
$("#azure-remove-yes").addEventListener("click", async () => {
  azureBusy = true;
  drawAzure();
  let failed = "";
  await invoke("azure_remove").catch((err) => { failed = String(err); });
  await readAzure();
  closeAzure();
  if (failed) azureMsg = { text: failed, bad: true, problem: azure.problem };
  azureBusy = false;
  drawAzure();
  azureSay(failed || "Key removed.");
  focusAzure(azure.saved ? $("#azure-remove") : azureKey);
});
azureRow.addEventListener("keydown", (e) => {
  if (e.key !== "Escape" || !azureDoing) return;
  e.preventDefault();
  e.stopPropagation();
  if (!azureBusy) openAzure(null, azureDoing === "change" ? "#azure-change" : "#azure-remove");
});

// ---------- Japanese dictionary ----------
let dictBusy = false;
function showDict(problem) { // problem: why the last download or removal failed
  if (dictBusy) return;
  invoke("dict_status").then((d) => {
    const note = $("#dict-note"), btn = $("#dict-btn");
    const base = "Reads kanji offline, so Japanese romaji works without Google.";
    btn.hidden = false;
    btn.disabled = false;
    btn.classList.remove("accent");
    if (d.source === "built-in") { note.textContent = `${base} Built into this version.`; btn.hidden = true; }
    else if (d.source === "downloaded") { note.textContent = `${base} Installed.`; btn.textContent = "Remove"; btn.dataset.act = "remove"; }
    else if (d.source === "loading") { note.textContent = `${base} Loading…`; btn.hidden = true; setTimeout(() => showDict(problem), 800); }
    else { note.textContent = `${base} One-time download, about ${d.sizeMb} MB.`; btn.textContent = "Download"; btn.dataset.act = "download"; btn.classList.add("accent"); }
    if (problem) note.textContent = problem;
  }).catch(() => {});
}
$("#dict-btn").addEventListener("click", async () => {
  const btn = $("#dict-btn");
  let problem;
  if (btn.dataset.act === "remove") {
    await invoke("dict_remove").catch((e) => { problem = String(e); });
    showDict(problem);
    return;
  }
  dictBusy = true;
  btn.disabled = true;
  btn.textContent = "Downloading…";
  await invoke("dict_download").catch((e) => { problem = String(e); });
  dictBusy = false;
  showDict(problem);
});
listen("dict_progress", (e) => {
  const { done, total } = e.payload || {};
  if (total) $("#dict-btn").textContent = `Downloading ${Math.min(100, Math.round((done / total) * 100))}%`;
});

// ---------- updates ----------
let upd = null;
let installing = false;
const ago = (ms) => {
  const m = Math.round((Date.now() - ms) / 60000);
  return m < 1 ? "just now" : m < 60 ? `${m} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} d ago`;
};
function showUpdate(u) {
  upd = u || upd;
  if (!upd) return;
  const note = $("#upd-note"), get = $("#upd-get"), chk = $("#upd-check");
  const when = upd.checkedMs ? ` Checked ${ago(upd.checkedMs)}.` : "";
  const avail = upd.status === "available";
  const skipped = avail && settings.skippedUpdate === upd.latest;
  const snoozed = avail && !skipped && (settings.updateSnoozeUntil || 0) > Date.now();
  get.hidden = !avail;
  const inst = $("#upd-install");
  inst.hidden = !avail || upd.channel === "local";
  if (!installing && !inst.dataset.confirm) inst.textContent = "Install update";
  $("#upd-later").hidden = !avail || skipped || snoozed;
  $("#upd-skip").hidden = !avail || skipped;
  chk.disabled = upd.status === "checking" || upd.status === "local";
  chk.hidden = avail; // nothing to check while an update is on offer
  note.textContent = {
    available: skipped ? `${upd.latest} is out (you skipped it). You have ${upd.current}.`
      : snoozed ? `${upd.latest} is out. Reminder paused until tomorrow.`
      : `${upd.latest} is out. You have ${upd.current}.`,
    current: `You have the newest version (${upd.current}).${when}`,
    checking: "Checking…",
    failed: `Couldn't reach GitHub.${when}`,
    local: "Your own build: no update checks.",
  }[upd.status] || "Not checked yet.";
  // sidebar pill
  let pill = $("#upd-pill");
  if (avail && !skipped && !snoozed) {
    if (!pill) {
      pill = document.createElement("button");
      pill.id = "upd-pill";
      pill.className = "upd-pill";
      pill.addEventListener("click", () => {
        clearSearch();
        showTab("window");
        $("#upd-section")?.scrollIntoView({ behavior: "smooth", block: "start" });
        const target = !$("#upd-install").hidden ? $("#upd-install") : $("#upd-get");
        target?.focus({ preventScroll: true });
      });
      $("#about").appendChild(pill);
    }
    pill.textContent = `Update: ${upd.latest}`;
  } else if (pill) pill.remove();
}
$("#upd-check").addEventListener("click", () => {
  showUpdate({ ...(upd || {}), status: "checking" });
  invoke("update_check").then(showUpdate).catch(() => showUpdate({ ...(upd || {}), status: "failed" }));
});
$("#upd-later").addEventListener("click", () => patch({ updateSnoozeUntil: Date.now() + 24 * 3600 * 1000 }));
$("#upd-skip").addEventListener("click", () => upd && patch({ skippedUpdate: upd.latest }));
// Install: first click asks, second click installs. Liriko closes while the installer runs.
$("#upd-install").addEventListener("click", async () => {
  const btn = $("#upd-install"), note = $("#upd-note");
  if (installing) return;
  if (!btn.dataset.confirm) {
    btn.dataset.confirm = "1";
    btn.textContent = "Install and restart?";
    setTimeout(() => { if (!installing) { delete btn.dataset.confirm; showUpdate(); } }, 6000);
    return;
  }
  installing = true;
  btn.disabled = true;
  btn.textContent = "Downloading…";
  try {
    await invoke("update_install");
    note.textContent = "Installing… Liriko will start again by itself.";
  } catch (e) {
    installing = false;
    delete btn.dataset.confirm;
    btn.disabled = false;
    showUpdate();
    note.textContent = `${e} You can still use the download page.`;
  }
});
listen("update_progress", (e) => {
  const { done, total } = e.payload || {};
  const btn = $("#upd-install");
  btn.textContent = total ? `Downloading ${Math.min(100, Math.round((done / total) * 100))}%` : "Downloading…";
  if (total && done >= total) btn.textContent = "Installing…";
});

$("#upd-get").addEventListener("click", () => upd && invoke("open_release", { url: upd.url }).catch(() => {}));
listen("update", (e) => showUpdate(e.payload));
listen("goto", (e) => { clearSearch(); showTab(String(e.payload)); });
invoke("start_tab").then((t) => { if (t) { clearSearch(); showTab(t); } }).catch(() => {});

// ---------- crash report ----------
$("#copy-report").addEventListener("click", async () => {
  const btn = $("#copy-report");
  try {
    const text = await invoke("crash_report");
    await navigator.clipboard.writeText(text);
    btn.textContent = "Copied";
  } catch (_) {
    btn.textContent = "Couldn't copy";
  }
  setTimeout(() => { btn.textContent = "Copy report"; }, 1500);
});

// ---------- battery saver status ----------
function showPower() {
  invoke("power_state").then((p) => {
    const base = "Lower frame rate and less checking in the background.";
    const now = p?.low ? "On now" : p?.battery ? "Off now (on battery)" : "Off now (plugged in)";
    $("#power-note").textContent = `${base} ${now}.`;
  }).catch(() => {});
}

$("#pv-bg").addEventListener("click", (e) => {
  const bright = $("#desk").classList.toggle("bright");
  e.currentTarget.setAttribute("aria-pressed", String(bright));
  e.currentTarget.textContent = bright ? "Dark bg" : "Bright bg";
});

// ---------- light / dark for this window ----------
const darkMQ = matchMedia("(prefers-color-scheme: dark)");
function applyUiTheme() {
  const pick = settings.uiTheme || "system";
  const theme = pick === "system" ? (darkMQ.matches ? "dark" : "light") : pick;
  document.documentElement.dataset.theme = theme;
}
darkMQ.addEventListener("change", applyUiTheme);
applyUiTheme();

function fill(s) {
  settings = s || {};
  applyUiTheme();
  for (const seg of $$("[data-key].seg, .swatches[data-key]")) {
    const v = String(settings[seg.dataset.key]).toLowerCase();
    for (const b of $$("button[value]", seg)) b.setAttribute("aria-pressed", String(b.value.toLowerCase() === v));
  }
  for (const el of $$("input[data-key]")) {
    const v = settings[el.dataset.key];
    if (el.type === "checkbox") el.checked = !!v;
    else if (el.type === "color") { if (/^#[0-9a-f]{6}$/i.test(v || "") && document.activeElement !== el) el.value = v; }
    else if (document.activeElement !== el) el.value = v ?? "";
  }
  for (const out of $$("output[data-for]")) out.textContent = fmt(out, settings[out.dataset.for]);
  for (const b of $$(".qt")) b.setAttribute("aria-pressed", String(QUICK[b.dataset.quick].on()));
  for (const row of $$("[data-key-row]")) {
    const k = row.dataset.keyRow;
    row.classList.toggle("changed", k in defaults && !same(settings[k], defaults[k]));
  }
  applyShowIf();
  showGooglePause();
  showAzure();
  if ($("#find").value.trim()) applySearch();
  renderChips();
  renderPresets();
  renderThemes();
  renderHotkeys();
  applyPreviewStyle();
  showArt();
  showPower();
  showDict();
  showUpdate();
  if (!guideChecked) { guideChecked = true; if (!settings.onboarded) openGuide(); }
}

for (const seg of $$("[data-key].seg, .swatches[data-key]")) {
  seg.addEventListener("click", (e) => {
    const b = e.target.closest("button[value]");
    if (!b) return;
    patch({ [seg.dataset.key]: seg.dataset.type === "number" ? Number(b.value) : b.value });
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

// reset-to-default buttons
for (const row of $$("[data-key-row]")) {
  const k = row.dataset.keyRow;
  const b = document.createElement("button");
  b.type = "button";
  b.className = "reset";
  b.title = "Reset to default";
  b.setAttribute("aria-label", "Reset to default");
  b.innerHTML = icon("reset");
  b.addEventListener("click", (e) => { e.preventDefault(); e.stopPropagation(); patch({ [k]: defaults[k] }); });
  const lbl = $(".lbl", row);
  lbl.after(b);
  if (row.tagName === "LABEL") {
    // LEARN(human): a label belongs to the first button or input inside it, and that is now the
    // reset button. Without this, a click on the text resets the setting instead of switching it.
    const input = $("input[data-key]", row);
    input.id ||= `set-${k}`;
    row.htmlFor = input.id;
    lbl.id = `name-${k}`;
    input.setAttribute("aria-labelledby", lbl.id); // so "Reset to default" isn't read as part of its name
  }
}

// ---------- language chips ----------
function renderChips() {
  const box = $("#chips");
  const at = document.activeElement;
  const focusedIdx = at && box.contains(at) && at.classList.contains("chip-x")
    ? $$(".chip-x", box).indexOf(at)
    : -1;
  for (const c of $$(".chip", box)) c.remove();
  for (const code of settings.excludedLangs || []) {
    const chip = document.createElement("span");
    chip.className = "chip";
    chip.append(code);
    const x = document.createElement("button");
    x.className = "chip-x";
    x.innerHTML = icon("x");
    x.setAttribute("aria-label", `Translate ${code} again`);
    x.addEventListener("click", () => patch({ excludedLangs: (settings.excludedLangs || []).filter((c) => c !== code) }));
    chip.appendChild(x);
    box.insertBefore(chip, $("#chip-in"));
  }
  if (focusedIdx >= 0) {
    const btns = $$(".chip-x", box);
    (btns[Math.min(focusedIdx, btns.length - 1)] || $("#chip-in"))?.focus();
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
  "karaoke", "artColors", "showNext", "spacious", "latinFirst",
  "frame", "frameColor", "frameColor2", "frameOpacity", "frameFit", "frameRadius", "framePadding", "frameShadow",
  "borderWidth", "borderColor", "borderStyle", "borderGlow"];
const THEME_KEYS = LOOK_KEYS.slice(LOOK_KEYS.indexOf("frame"));

// ---------- theme starting points ----------
const CLEAR = { frame: "none", borderWidth: 0, borderGlow: false, frameShadow: false, frameFit: "lyrics" };
const THEMES = [
  { name: "Clear", look: { ...CLEAR } },
  { name: "Dark box", look: { ...CLEAR, frame: "solid", frameColor: "#080a0e", frameOpacity: 0.8, frameRadius: 12, framePadding: 14 } },
  { name: "Glass", look: { ...CLEAR, frame: "glass", frameColor: "#1d2433", frameOpacity: 0.7, frameRadius: 18, framePadding: 16,
      borderWidth: 1, borderColor: "#ffffff", borderStyle: "solid", frameShadow: true } },
  { name: "Neon", look: { ...CLEAR, frame: "solid", frameColor: "#05060a", frameOpacity: 0.55, frameRadius: 16, framePadding: 16,
      borderWidth: 2, borderColor: "accent", borderStyle: "solid", borderGlow: true } },
  { name: "Sunset", look: { ...CLEAR, frame: "gradient", frameColor: "#ff5f6d", frameColor2: "#ffc371", frameOpacity: 0.6,
      frameRadius: 22, framePadding: 18, frameShadow: true } },
  { name: "Album art", look: { ...CLEAR, frame: "art", frameColor: "#0b0e15", frameOpacity: 0.75, frameRadius: 18, framePadding: 18, frameShadow: true } },
  { name: "Retro", look: { ...CLEAR, frame: "solid", frameColor: "#000000", frameOpacity: 0.85, frameRadius: 0, framePadding: 12,
      borderWidth: 2, borderColor: "#33ff66", borderStyle: "dashed" } },
  { name: "Stage light", look: { ...CLEAR, frame: "gradient", frameColor: "#0b0e15", frameColor2: "accent", frameOpacity: 0.7,
      frameFit: "window", frameRadius: 20, framePadding: 16, borderWidth: 1, borderColor: "accent", borderStyle: "solid" } },
];
function renderThemes() {
  const box = $("#themes");
  if (!box.childElementCount) {
    for (const t of THEMES) {
      const b = document.createElement("button");
      b.type = "button";
      b.className = "theme";
      b.innerHTML = `<span class="tdemo"><span class="frame-hug">Aa あ</span></span><span class="tname"></span>`;
      $(".tname", b).textContent = t.name;
      R.applyFrame($(".tdemo", b), { ...defaults, ...t.look, frameFit: "lyrics" }, lastArt, 0.6);
      b.addEventListener("click", () => patch(t.look));
      box.appendChild(b);
    }
  }
  [...box.children].forEach((b, i) => {
    const t = { ...defaults, ...THEMES[i].look };
    const on = THEME_KEYS.every((k) => !(k in t) || same(settings[k], t[k]));
    b.setAttribute("aria-pressed", String(on));
  });
}

// ---------- share a look ----------
const share = $("#share");
let shareMode = "import";
function openShare(mode) {
  shareMode = mode;
  const exp = mode === "export";
  $("#share-title").textContent = exp ? "Copy this look" : "Paste a look";
  $("#share-help").textContent = exp ? "Send this text to someone. They paste it under Theme, Share." : "Paste the text someone shared with you. It is added to your saved looks.";
  $("#share-go").textContent = exp ? "Copy" : "Add look";
  $("#share-name").hidden = exp;
  $("#share-err").textContent = "";
  const text = $("#share-text");
  if (exp) {
    const look = {};
    for (const k of LOOK_KEYS) look[k] = settings[k];
    text.value = JSON.stringify({ liriko: "look", version: 1, look }, null, 1);
    text.readOnly = true;
  } else {
    text.value = "";
    text.readOnly = false;
    $("#share-name").value = "";
  }
  share.hidden = false;
  (exp ? $("#share-go") : text).focus();
}
function closeShare() { share.hidden = true; }
$("#theme-save-look").addEventListener("click", () => {
  clearSearch();
  showTab("look");
  $("#save-look").hidden = false;
  $("#look-name").focus();
});
$("#look-export").addEventListener("click", () => openShare("export"));
$("#look-import").addEventListener("click", () => openShare("import"));
function trapModal(dialog, onClose, dismissBackdrop = false) {
  dialog.addEventListener("keydown", (e) => {
    if (e.key === "Escape") { e.preventDefault(); onClose(); return; }
    if (e.key !== "Tab") return;
    const focusable = $$("button, input, textarea, [tabindex]:not([tabindex='-1'])", dialog)
      .filter((el) => !el.hidden && !el.disabled && el.offsetParent !== null);
    if (!focusable.length) return;
    const first = focusable[0], last = focusable[focusable.length - 1];
    if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus(); }
    else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus(); }
  });
  if (dismissBackdrop) dialog.addEventListener("click", (e) => { if (e.target === dialog) onClose(); });
}
$("#share-close").addEventListener("click", closeShare);
trapModal(share, closeShare, true);
trapModal($("#guide"), closeGuide, false);
$("#share-form").addEventListener("submit", async (e) => {
  e.preventDefault();
  const text = $("#share-text");
  if (shareMode === "export") {
    text.select();
    try { await navigator.clipboard.writeText(text.value); } catch (_) { document.execCommand("copy"); }
    $("#share-go").textContent = "Copied";
    setTimeout(closeShare, 700);
    return;
  }
  let data;
  try { data = JSON.parse(text.value); } catch (_) { $("#share-err").textContent = "That is not a Liriko look. Paste the whole text, including the { } brackets."; return; }
  const src = data && typeof data.look === "object" ? data.look : data;
  const look = {};
  for (const k of [...LOOK_KEYS, "backdrop"]) if (src && k in src && typeof src[k] !== "object") look[k] = src[k];
  if (!Object.keys(look).length) { $("#share-err").textContent = "No look settings found in that text."; return; }
  const name = $("#share-name").value.trim() || (typeof data.name === "string" && data.name.slice(0, 28)) || `Shared look ${(settings.presets || []).length + 1}`;
  const others = (settings.presets || []).filter((p) => p.name.toLowerCase() !== name.toLowerCase());
  await patch({ presets: [...others, { name, look }] });
  closeShare();
  const i = others.length;
  invoke("apply_preset_cmd", { index: i });
});

function presetButtons(box, editable) {
  const at = document.activeElement;
  const keep = at && box.contains(at) ? { cls: at.className, idx: Number(at.dataset.idx) } : null;
  box.textContent = "";
  (settings.presets || []).forEach((p, i) => {
    const wrap = document.createElement("span");
    wrap.className = "preset";
    const apply = document.createElement("button");
    apply.className = "apply";
    apply.dataset.idx = String(i);
    apply.textContent = p.name;
    apply.addEventListener("click", () => invoke("apply_preset_cmd", { index: i }));
    wrap.appendChild(apply);
    if (editable) {
      const del = document.createElement("button");
      del.className = "del";
      del.dataset.idx = String(i);
      del.innerHTML = icon("x");
      del.setAttribute("aria-label", `Delete look ${p.name}`);
      del.addEventListener("click", () => {
        if (!del.dataset.confirm) {
          del.dataset.confirm = "1";
          del.classList.add("confirm");
          del.textContent = "Delete?";
          del.setAttribute("aria-label", `Confirm delete look ${p.name}`);
          setTimeout(() => {
            if (del.isConnected && del.dataset.confirm) {
              delete del.dataset.confirm;
              del.classList.remove("confirm");
              del.innerHTML = icon("x");
              del.setAttribute("aria-label", `Delete look ${p.name}`);
            }
          }, 4000);
          return;
        }
        patch({ presets: settings.presets.filter((_, k) => k !== i) });
      });
      wrap.appendChild(del);
    }
    box.appendChild(wrap);
  });
  if (editable) {
    const add = document.createElement("span");
    add.className = "preset add";
    add.innerHTML = `<button type="button" class="add-btn">${icon("plus")}Save current look</button>`;
    add.firstChild.addEventListener("click", () => { $("#save-look").hidden = false; $("#look-name").focus(); });
    box.appendChild(add);
  }
  if (keep) {
    const same = keep.cls === "add-btn"
      ? $(".add-btn", box)
      : $$("button." + keep.cls, box)[Math.min(keep.idx, (settings.presets || []).length - 1)];
    (same || $(".add-btn", box) || $("button", box))?.focus();
  }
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
  $("#save-look").hidden = true;
});
$("#save-cancel").addEventListener("click", () => { $("#save-look").hidden = true; });

// ---------- lyrics search ----------
const fmtTime = (s) => (s > 0 ? `${Math.floor(s / 60)}:${String(Math.round(s % 60)).padStart(2, "0")}` : "");
function msg(box, text) { box.textContent = ""; const m = document.createElement("div"); m.className = "msg"; m.textContent = text; box.appendChild(m); }
$("#search").addEventListener("submit", async (e) => {
  e.preventDefault();
  const artist = $("#q-artist").value, title = $("#q-title").value;
  const box = $("#results");
  if (!title.trim()) return msg(box, "Type the song title first.");
  msg(box, settings.musixmatch ? "Searching LRCLib and Musixmatch…" : "Searching LRCLib…");
  let hits = [];
  try { hits = await invoke("search_lyrics", { artist, title }); }
  catch (err) { return msg(box, String(err)); }
  box.textContent = "";
  if (!hits.length) return msg(box, "Nothing found. Try the title only, or the original-language title.");
  for (const h of hits) {
    const row = document.createElement("div"); row.className = "hit";
    const t1 = document.createElement("div"); t1.className = "t"; t1.textContent = h.label;
    const m = document.createElement("div"); m.className = "m";
    const k = document.createElement("span"); k.className = `kind ${h.kind}`; k.textContent = h.kind;
    m.append(k, `${h.provider === "musixmatch" ? "Musixmatch" : "LRCLib"}${h.duration ? `, ${fmtTime(h.duration)}` : ""}`);
    const p = document.createElement("div"); p.className = "p"; p.textContent = h.preview;
    const use = document.createElement("button"); use.className = "btn accent use"; use.textContent = "Use";
    use.addEventListener("click", async () => {
      try { await invoke("use_search_result", { index: h.index }); use.textContent = "In use"; use.disabled = true; }
      catch (err) { use.textContent = String(err || "Play the song first"); }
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

// ---------- shortcuts ----------
const HK_LABELS = {
  toggle: "Show or hide lyrics", stage: "Classic or karaoke stage", align: "Change alignment",
  mini: "Mini player", unlock: "Unlock or lock the window", next: "Next lyrics match",
  tap: "Tap sync", earlier: "Lyrics earlier", later: "Lyrics later", reset_offset: "Reset timing",
};
const ARROWS = { Left: "←", Right: "→", Up: "↑", Down: "↓" };
const pretty = (s) => (s ? s.split("+").map((p) => ARROWS[p] || p).join(" + ") : "Off");
let recording = null;

function renderHotkeys() {
  const box = $("#hk-list");
  const at = document.activeElement;
  const keep = at && box.contains(at) ? { action: at.dataset.action, reset: at.classList.contains("reset") } : null;
  const map = settings.hotkeys || {};
  box.textContent = "";
  for (const el of $$("[data-hk]")) { // the first-run guide
    el.replaceChildren(...pretty(map[el.dataset.hk]).split(" + ").map((k) => Object.assign(document.createElement("kbd"), { textContent: k })));
  }
  for (const action of Object.keys(HK_LABELS)) {
    const row = document.createElement("div"); row.className = "row";
    const lbl = document.createElement("div"); lbl.className = "lbl"; lbl.textContent = HK_LABELS[action];
    const key = document.createElement("button"); key.className = "hk-key";
    key.dataset.action = action;
    key.textContent = recording === action ? "Press keys…" : pretty(map[action]);
    key.classList.toggle("off", !map[action]);
    key.classList.toggle("rec", recording === action);
    key.addEventListener("click", () => { recording = action; renderHotkeys(); });
    row.append(lbl, key);
    if (defaults.hotkeys && (map[action] || "") !== (defaults.hotkeys[action] || "")) {
      const r = document.createElement("button");
      r.className = "reset"; r.dataset.action = action; r.title = "Reset to default"; r.innerHTML = icon("reset");
      r.addEventListener("click", () => saveHotkey(action, defaults.hotkeys[action] || ""));
      row.classList.add("changed");
      lbl.after(r);
    }
    box.appendChild(row);
  }
  if (keep?.action) {
    const btn = (keep.reset && $(`button.reset[data-action="${keep.action}"]`, box))
      || $(`button.hk-key[data-action="${keep.action}"]`, box);
    btn?.focus();
  }
}
function keyName(code) {
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return code.slice(5);
  if (code.startsWith("Arrow")) return code.slice(5);
  return code;
}
window.addEventListener("keydown", (e) => {
  if (!recording) return;
  e.preventDefault(); e.stopPropagation();
  const action = recording;
  if (e.key === "Escape") { recording = null; renderHotkeys(); return; }
  if (e.key === "Backspace" || e.key === "Delete") { recording = null; saveHotkey(action, ""); return; }
  if (["Control", "Alt", "Shift", "Meta"].includes(e.key)) return;
  const mods = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  const k = keyName(e.code);
  if (!mods.length && !/^F\d+$/.test(k)) { showProblems(["Use at least one of Ctrl, Alt, Shift or the Windows/Super key with the key."]); return; }
  recording = null;
  saveHotkey(action, [...mods, k].join("+"));
}, true);
function saveHotkey(action, keys) {
  const map = { ...(settings.hotkeys || {}) };
  const clash = keys && Object.entries(map).find(([a, k]) => a !== action && (k || "").toLowerCase() === keys.toLowerCase());
  if (clash) { showProblems([`${pretty(keys)} is already used for “${HK_LABELS[clash[0]]}”.`]); renderHotkeys(); return; }
  map[action] = keys;
  showProblems([]);
  patch({ hotkeys: map });
}
function showProblems(list) {
  const el = $("#hk-problems");
  el.hidden = !list.length;
  el.textContent = list.join(" ");
}
$("#hk-reset").addEventListener("click", () => { showProblems([]); if (defaults.hotkeys) patch({ hotkeys: { ...defaults.hotkeys } }); });

// ---------- first-run guide ----------
let guideChecked = false;
let guideStep = 1;
function showStep(n) {
  guideStep = n;
  for (const s of $$(".guide-card section")) s.hidden = Number(s.dataset.step) !== n;
  $$(".guide-steps li").forEach((li, i) => li.classList.toggle("on", i < n));
  $(`.guide-card section[data-step="${n}"] .accent`)?.focus();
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

function sourceText(l) {
  const name = l.provider === "musixmatch" ? "Musixmatch" : "LRCLib";
  return `${name}, ${R.syncKind(l)}`;
}
function showLyricsInfo(l) {
  lyrics = l;
  const v = Number(l?.offset || 0);
  $("#offset").textContent = `${v > 0 ? "+" : v < 0 ? "−" : ""}${Math.abs(v).toFixed(2)} s`;
  const src = $("#source");
  const badge = $("#now-src");
  badge.hidden = true;
  if (!l || l.status === "idle") src.textContent = "Nothing loaded yet";
  else if (l.status === "loading") src.textContent = "Looking for lyrics…";
  else if (l.status === "none") src.textContent = "No lyrics found for this song";
  else if (l.status === "trying") src.textContent = R.TRYING_TEXT;
  else {
    const of = l.candidateCount > 1 ? `, match ${l.candidateIndex + 1} of ${l.candidateCount}` : "";
    src.textContent = `${sourceText(l)}${of}: ${l.label}`;
    badge.textContent = sourceText(l);
    badge.hidden = false;
  }
  $("#next").disabled = !(l && l.candidateCount > 1);
}
function showTrack() {
  $("#now-title").textContent = track ? track.title : "Nothing playing";
  $("#now-sub").textContent = track ? track.artist || "Unknown artist" : "Play a song anywhere on your PC";
}
let lastArt = "";
async function showArt() {
  const url = art && track && art.trackId === track.id ? art.url : "";
  const img = $("#now-art");
  if (url) img.src = url; else img.removeAttribute("src");
  const bd = $("#backdrop");
  if (url !== lastArt) {
    lastArt = url;
    bd.style.setProperty("--art-img", url ? `url("${url}")` : "none");
    bd.classList.toggle("on", !!url);
    R.applyFrame($("#desk"), settings, url, 0.62);
  }
  const accent = settings.artColors && url ? await R.pickAccent(url, DEFAULT_ACCENT) : DEFAULT_ACCENT;
  document.documentElement.style.setProperty("--art-accent", accent);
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
  R.applyFrame($("#desk"), settings, lastArt, 0.62);
  pvWin.style.setProperty("--fs", (settings.fontScale || 1) * 0.62);
  pvWin.style.setProperty("--ol", settings.outline ?? 1);
  pvWin.style.setProperty("--main", settings.textColor || "#ffffff");
  pvWin.style.setProperty("--accent", "var(--art-accent, #6cffd4)");
  pvClassic.reset();
  pvStage.reset();
}

const reduceMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
const pvTag = $("#pv-tag");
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
    karaoke: !!settings.karaoke, romanize: !!settings.romanize, translate: !!settings.translate && !!(settings.google || settings.azure),
    valign: settings.valign || "bottom", stageLines: settings.stageLines || 5, latinFirst: !!settings.latinFirst,
  };
  if (settings.layout === "stage") pvStage.render(src, e, idx, o);
  else pvClassic.render(src, e, idx, o);
  requestAnimationFrame(tick);
}

// ---------- start ----------
(async () => {
  try { defaults = await invoke("settings_defaults"); } catch (_) { defaults = {}; }

  await listen("settings", (e) => fill(e.payload));
  await listen("lyrics", (e) => showLyricsInfo(e.payload));
  await listen("track", (e) => {
    const changed = track?.id !== e.payload.id;
    track = e.payload;
    if (changed) { showTrack(); showArt(); prefillSearch(); }
  });
  await listen("art", (e) => { art = e.payload; showArt(); });
  await listen("hotkey_problems", (e) => showProblems(e.payload || []));
  await listen("google_pause", (e) => showGooglePause(e.payload));
  await listen("azure_problem", () => showAzure());

  const snap = await invoke("get_snapshot");
  track = snap.track; art = snap.art;
  fill(snap.settings);
  showTrack();
  showLyricsInfo(snap.lyrics);
  prefillSearch();
  invoke("hotkey_problems").then(showProblems).catch(() => {});
  invoke("google_pause").then((until) => showGooglePause(until || 0)).catch(() => {});

  const os = await invoke("platform").catch(() => "windows");
  document.documentElement.dataset.os = os;
  for (const el of $$("[data-os]")) if (!el.dataset.os.split(" ").includes(os)) el.remove();
  if (os !== "windows") {
    for (const el of $$(".lbl")) if (el.firstChild && el.firstChild.nodeType === 3) el.firstChild.textContent = el.firstChild.textContent.replace("Start with Windows", "Start at login");
  }

  invoke("app_info").then((i) => {
    if (i && i.waylandCommand) showWaylandKeys(i.waylandCommand);
    if (i && i.discord === false) {
      $$('[data-key="discord"] button').forEach((b) => { b.disabled = true; });
      $("#discord-note").textContent = "Not available in this build yet.";
    }
  }).catch(() => {});
  invoke("app_info").then((i) => {
    const names = { stable: "Stable", beta: "Beta", dev: "Dev build", local: "Local build" };
    const el = $("#about");
    el.textContent = "";
    const v = document.createElement("strong"); v.textContent = `Version ${i.version}`;
    const ch = document.createElement("span"); ch.className = `ch ${i.channel}`;
    ch.textContent = (names[i.channel] || i.channel) + (i.build && i.channel !== "stable" ? ` #${i.build}` : "");
    el.append(v, ch);
    invoke("update_state").then(showUpdate).catch(() => {});
  }).catch(() => {});

  const mons = await invoke("list_monitors").catch(() => []);
  const box = $("#monitors");
  if (!mons.length) box.textContent = "Only one screen found";
  mons.forEach((name, i) => {
    const b = document.createElement("button");
    b.className = "btn";
    b.textContent = name;
    b.addEventListener("click", () => invoke("move_monitor", { index: i }));
    box.appendChild(b);
  });
  requestAnimationFrame(tick);
})();
