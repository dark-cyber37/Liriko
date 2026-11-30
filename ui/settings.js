const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

let settings = {};
const patch = (p) => invoke("set_settings", { patch: p }).catch((e) => console.error(e));

function fill(s) {
  settings = s || {};
  for (const el of document.querySelectorAll("[data-key]")) {
    const k = el.dataset.key;
    if (document.activeElement === el && el.type !== "checkbox") continue;
    if (el.type === "checkbox") el.checked = !!settings[k];
    else el.value = settings[k] ?? "";
    const out = document.querySelector(`output[data-for="${k}"]`);
    if (out) out.textContent = Number(settings[k]).toFixed(2);
  }
  const ex = document.getElementById("excluded");
  if (document.activeElement !== ex) ex.value = (settings.excludedLangs || []).join(", ");
}

for (const el of document.querySelectorAll("[data-key]")) {
  const k = el.dataset.key;
  const send = () => {
    let v = el.type === "checkbox" ? el.checked : el.type === "range" ? Number(el.value) : el.value;
    const out = document.querySelector(`output[data-for="${k}"]`);
    if (out) out.textContent = Number(v).toFixed(2);
    patch({ [k]: v });
  };
  el.addEventListener(el.type === "range" || el.type === "color" ? "input" : "change", send);
}

document.getElementById("excluded").addEventListener("change", (e) => {
  const langs = e.target.value.split(/[\s,]+/).map((x) => x.trim().toLowerCase()).filter(Boolean);
  patch({ excludedLangs: [...new Set(langs)] });
});

for (const b of document.querySelectorAll("[data-offset]")) {
  b.addEventListener("click", () => invoke("nudge_offset", { delta: Number(b.dataset.offset) }));
}
for (const b of document.querySelectorAll("[data-preset]")) {
  b.addEventListener("click", () => invoke("move_preset", { preset: b.dataset.preset }));
}
document.getElementById("next").addEventListener("click", () => invoke("next_candidate"));

function showOffset(l) {
  const v = Number(l?.offset || 0);
  document.getElementById("offset").textContent = `${v >= 0 ? "+" : ""}${v.toFixed(2)} s`;
}

(async () => {
  await listen("settings", (e) => fill(e.payload));
  await listen("lyrics", (e) => showOffset(e.payload));
  const snap = await invoke("get_snapshot");
  fill(snap.settings);
  showOffset(snap.lyrics);
  const mons = await invoke("list_monitors");
  const box = document.getElementById("monitors");
  if (!mons.length) box.textContent = "—";
  mons.forEach((name, i) => {
    const b = document.createElement("button");
    b.textContent = name;
    b.addEventListener("click", () => invoke("move_monitor", { index: i }));
    box.appendChild(b);
  });
})();
