// The segmented control: sections of one kind each, in one outline.
// choice: one of its segments is picked; toggle: each on or off by itself; act: does something and stays as it is;
// menu: opens a list; value: a number dragged or typed.
const P = (d, extra = "") => `<path d="${d}" fill="none" stroke="currentColor" stroke-width="1.3" ${extra.includes("linecap") ? "" : 'stroke-linecap="round" stroke-linejoin="round"'} ${extra}/>`;
const ICONS = {
  across: P("M2.5 8h11M10 4.5 13.5 8 10 11.5"), down: P("M8 2.5v11M4.5 10 8 13.5 11.5 10"),
  gear: P("M8 5.8a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 0 0 0-4.4M8 1.8v2M8 12.2v2M1.8 8h2M12.2 8h2M3.6 3.6 5 5M11 11l1.4 1.4M12.4 3.6 11 5M5 11l-1.4 1.4"),
  follow: '<path d="M3 3h10L8 9.5z" fill="currentColor"/>' + P("M8 9v4.5"),
  range: P("M3 3v10M13 3v10M3 8h10"), rect: P("M2.5 4h11v8h-11z", 'stroke-dasharray="2.2 2"'),
  lasso: P("M8 3c3.2 0 5.3 1.5 5.3 3.6S11 10.2 8 10.2 2.7 8.7 2.7 6.6 4.8 3 8 3M6 10l1.5 3.5"), wave: P("M2 10.500c2-9 4-7 5.5-2.500s4 5 6.5-3.5"),
  x: P("M4.5 4.500l7 7M11.5 4.500l-7 7"), theme: P("M8 2.500a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11") + '<path d="M8 2.500a5.5 5.5 0 0 1 0 11z" fill="currentColor"/>',
  panel: P("M2.5 3.500h11v9h-11zM10 3.500v9"), left: P("M2.5 3.500h11v9h-11z") + '<path d="M3 4h3.500v8H3z" fill="currentColor"/>',
  right: P("M2.5 3.500h11v9h-11z") + '<path d="M9.5 4H13v8H9.500z" fill="currentColor"/>', float: P("M2.5 3.500h11v9h-11z") + '<path d="M6 6h5v4H6z" fill="currentColor"/>',
  prev: P("M9.5 4.5 6 8l3.5 3.5"), next: P("M6.5 4.5 10 8l-3.5 3.5"), unfold: P("M9.5 3H13v3.500M13 3 9.5 6.500M6.5 13H3V9.500M3 13l3.5-3.5"), fold: P("M13 6.500H9.500V3M9.5 6.5 13 3M3 9.500h3.500V13M6.5 9.5 3 13"),
  wand: P("M3 13l7-7M11.5 2v2.500M13.5 6H11M9 3.5 8 2.500M13 9l-1-1"), info: P("M8 2.500a5.5 5.5 0 1 0 0 11 5.5 5.5 0 0 0 0-11M8 7.500V11M8 5v.2"), list: P("M3 4.500h10M3 8h10M3 11.500h10"), plus: P("M8 3v10M3 8h10"),
  pause: P("M5.5 4v8M10.5 4v8"), step: P("M4 4v8l5.5-4zM12 4v8"),
  rA: P("M1.5 8h13M3 7.5V3M8 7.5V3M13 7.5V3M5.5 8.5V12M10.5 8.5V12", 'stroke-linecap="butt"'), rB: P("M3 6V2M8 6V2M13 6V2M1.5 6h13M1.5 10h13M3 10v4M8 10v4M13 10v4", 'stroke-linecap="butt"'), rC: P("M1.5 12h13M3 12V4M8 12V4M13 12V4M5.5 12V8M10.5 12V8", 'stroke-linecap="butt"'),
};
const icon = (n, s = 14) => `<svg width="${s}" height="${s}" viewBox="0 0 16 16">${ICONS[n]}</svg>`;
const CARET = '<svg class="car" width="8" height="8" viewBox="0 0 8 8"><path d="M1.5 5.5 4 3l2.5 2.5" fill="none" stroke="currentColor" stroke-width="1.2"/></svg>';
const esc = (s) => s.replace(/&/g, "&amp;").replace(/"/g, "&quot;");

// seg([{kind, items: [{i, t, tip, off, on, cls}]}], size) as markup; wire() makes every one on the page live.
function seg(secs, size = 20) {
  const part = (s) => `<div class="sec ${s.kind}">${s.kind === "choice" ? '<div class="mark"></div>' : ""}${s.items.map((it) =>
    `<div class="s ${it.t ? "" : "ic"} ${it.on ? "on" : ""} ${it.off ? "off" : ""} ${it.cls || ""}" tabindex="${it.off ? -1 : 0}" data-tip="${esc(it.tip || it.t || "")}" ${it.off ? `data-why="${esc(it.off)}"` : ""}>${
      it.i ? icon(it.i, size === 16 ? (it.i[0] === "r" && it.i.length === 2 ? 14 : 11) : size === 24 ? 16 : 14) : ""}${it.t || ""}${s.kind === "menu" ? CARET : ""}</div>`).join("")}</div>`;
  return `<div class="seg s${size}">${secs.map(part).join("")}</div>`;
}
function place(root = document) {
  root.querySelectorAll(".seg .choice").forEach((sec) => {
    const on = sec.querySelector(".s.on"), mark = sec.querySelector(".mark");
    if (!on || !mark) return;
    mark.style.left = on.offsetLeft + "px"; mark.style.width = on.offsetWidth - (sec.closest(".vp") ? 4 : 0) + "px";
  });
}
document.addEventListener("click", (e) => {
  const s = e.target.closest?.(".seg .s");
  if (!s || s.classList.contains("off")) return;
  const sec = s.parentElement;
  if (sec.classList.contains("choice")) { sec.querySelectorAll(".s").forEach((o) => o.classList.toggle("on", o === s)); place(sec.closest(".seg").parentElement); }
  if (sec.classList.contains("toggle")) s.classList.toggle("on");
  if (sec.classList.contains("menu")) s.classList.toggle("open");
});
document.addEventListener("keydown", (e) => { if ((e.key === " " || e.key === "Enter") && e.target.matches?.(".s,.k")) { e.preventDefault(); e.target.click(); } });

const ch = (...items) => ({ kind: "choice", items }), tg = (...items) => ({ kind: "toggle", items }), ac = (...items) => ({ kind: "act", items }),
  mn = (...items) => ({ kind: "menu", items }), vl = (...items) => ({ kind: "value", items });
const cap = (t) => `<span class="cap">${t}</span>`;

const HEAD = () => seg([ch({ i: "across", tip: "Time runs across", on: 1 }, { i: "down", tip: "Time runs down" }), mn({ i: "gear", tip: "View settings" })]);
const RULER = () => seg([ch({ t: "A", tip: "Ruler A: the instrument scale", on: 1 }, { t: "B", tip: "Ruler B: two scales facing each other" }, { t: "C", tip: "Ruler C: one compact scale" }), tg({ i: "follow", tip: "Following: the cursor stays at its place. Click to stop", on: 1 })], 16);
const RULER2 = () => seg([ch({ i: "rA", tip: "Instrument scale", on: 1 }, { i: "rB", tip: "Two scales facing each other" }, { i: "rC", tip: "One compact scale" }), tg({ i: "follow", tip: "Following: the cursor stays at its place. Click to stop", on: 1 })], 16);
const TOOLS = () => seg([ch({ i: "range", tip: "Select a time range", on: 1 }, { i: "rect", tip: "Select a rectangle" }, { i: "lasso", tip: "Select with a lasso" }, { i: "wave", tip: "Select with a stroke" })]);
const WIDTH = () => seg([mn({ t: "10 s", tip: "Width of the window in time" })]);
const img = (n) => `<img src="today/${n}.png" alt="today">`;
const no = (t) => `<span class="none">${t}</span>`;

// [name, place, today, new, note]
const GROUPS = [
  ["Timeline", [
    ["Direction and settings", "timeline head", img("head"), HEAD(), "Two sections: a choice, and a menu. The full-height line says that the gear is not a third direction."],
    ["Ruler style and follow", "ruler head", img("ruler"), RULER(), "16 px size."],
    ["The same with pictures", "ruler head", img("ruler"), RULER2(), "Each segment draws its ruler. A, B and C say nothing."],
    ["Selection tools", "bottom bar", img("tools"), `${TOOLS()} ${WIDTH()}`, "The width stays a control of its own: it is about the view, not the selection."],
    ["Selection chip", "bottom bar", img("chip"), seg([{ kind: "label", items: [{ t: "Range", tip: "What is selected" }] }, ac({ i: "x", tip: "Clear the selection" })]), "The name is a label and takes no click."],
    ["Transport", "bottom bar", img("transport-off"), no("Its own widget: page Transport"), ""],
  ]],
  ["Views in Scopewright", [
    ["Histogram", "toolbar", img("histogram"), seg([ch({ t: "Counts", tip: "Bars count the values in each bin", on: 1 }, { t: "CCDF", tip: "Bars show the share of values at or above each bin" })]) + seg([tg({ t: "log x", tip: "Bins of equal ratio", on: 1 }, { t: "log y", tip: "A log height axis", on: 1 }), vl({ t: "40 bins", tip: "Number of bins: drag or type" })]) + seg([ac({ t: "Fit selection", tip: "Fit a power law over the selected bins' values" }, { t: "No fit", off: "No law is fitted" }, { t: "Clear", tip: "End the selection" })]), "Three controls, one per subject: measure, axes, fit. It fits on one line."],
    ["Spectrum", "toolbar", img("spectrum"), seg([tg({ t: "Hold", tip: "Keeps the span shown while you select others" }), mn({ t: "FFT 4096", tip: "The FFT's size in points" }, { t: "Hann", tip: "The window of each frame" }), tg({ t: "log frequency", tip: "Frequency on a log axis" })]), ""],
    ["Device API", "tree header", img("tree"), cap("Arrays") + seg([ch({ t: "Stack", tip: "One element of each array", on: 1 }, { t: "Unroll", tip: "All elements of each array" })]) + cap("&nbsp;Values") + seg([ch({ t: "Rust", tip: "Values as Rust expressions", on: 1 }, { t: "Debug", tip: "Values in Rust's debug form" })]), ""],
    ["Unfold, fold, dedicated views", "tree header", img("tree-icons"), seg([ac({ i: "unfold", tip: "Unfold all" }, { i: "fold", tip: "Fold all" }, { i: "wand", tip: "Open all dedicated views" })]), ""],
    ["Array index", "tree", img("stepper"), seg([ac({ i: "prev", off: "This is the first element" }), vl({ t: "0", tip: "Index: drag or type" }), ac({ i: "next", tip: "Next element" })]), "The same control is every stepper: value digits, FFT size."],
    ["Stream", "tree", no("Two small buttons, Pause and Clear"), seg([ac({ i: "pause", t: "Pause", tip: "Hold the items shown; the stream stays open" }, { t: "Clear", tip: "Forget the items shown" })]), ""],
    ["UART send", "terminal", img("uart"), cap("as") + seg([ch({ t: "text", on: 1, tip: "Send the text as typed" }, { t: "hex", tip: "Send bytes: 01 a0 ff" }), mn({ t: "LF", tip: "Line end added" })]) + seg([ac({ t: "Send", tip: "Send the line" }, { t: "Break", tip: "Hold the line low" })]), "A choice of two needs no list."],
    ["Take layout", "Sources", no("Two Segmented and a row of chips"), seg([ch({ t: "One track", on: 1, tip: "One track holds every channel" }, { t: "A track each", tip: "Each channel gets a track" })]) + cap("&nbsp;channels") + seg([tg({ t: "1", on: 1, tip: "Channel 1 is recorded" }, { t: "2", on: 1, tip: "Channel 2 is recorded" }, { t: "3", tip: "Channel 3 is left out" }, { t: "4", on: 1, tip: "Channel 4 is recorded" })]), "Toggles beside each other each keep their own underline."],
    ["Comment state", "comments panel", img("comments"), seg([ch({ t: "All", on: 1, tip: "Every thread" }, { t: "Open", tip: "Open threads" }, { t: "Resolved", tip: "Resolved threads" })]), ""],
    ["Idle time", "view settings", no("Two radio buttons"), seg([ch({ t: "Folded", on: 1, tip: "Idle time folded" }, { t: "True time", tip: "Idle time at its length" })]), ""],
  ]],
  ["The shell and its crates", [
    ["Theme, settings, panel", "top bar", img("topbar"), seg([ac({ i: "theme", tip: "Dark, light or system" }), mn({ i: "gear", tip: "Settings" }), tg({ i: "panel", tip: "Right panel", on: 1 })], 24), "As high as the bar."],
    ["Tab tools", "tab strip", img("tab"), seg([mn({ i: "info", tip: "About this view" }, { i: "list", tip: "View menu" }), ac({ i: "plus", tip: "Add a view" })]), ""],
    ["Panel place", "panel menu", no("Three menu entries"), seg([ch({ i: "left", tip: "Dock left", on: 1 }, { i: "right", tip: "Dock right" }, { i: "float", tip: "Float" })]), ""],
    ["Backdrop renderer, mark", "settings", img("renderer") + img("mark"), seg([ch({ t: "Shader", on: 1, tip: "Drawn on the GPU" }, { t: "CPU painter", tip: "Drawn by egui" })]) + seg([ch({ t: "Dots", on: 1, tip: "A grid of dots" }, { t: "Squares", tip: "A grid of squares" })]), ""],
    ["Look follows", "settings", no("Segmented, text only"), seg([ch({ t: "Desktop", on: 1, tip: "Follow the desktop" }, { t: "Brand", tip: "The brand colours" }, { t: "Fixed", tip: "A chosen look" })]), "Also language, density, lights, bit grouping: all use Segmented today."],
    ["3D mouse moves", "settings", no("Two radio buttons"), seg([ch({ t: "the content", on: 1, tip: "Content follows the puck" }, { t: "the camera", tip: "The puck moves the camera" })]), ""],
    ["Physics layout", "demo", no("Two buttons"), seg([ac({ i: "pause", t: "Pause", tip: "Stop the simulation" }, { i: "step", t: "Step", off: "Pause first: a running world steps by itself" })]), ""],
  ]],
];
