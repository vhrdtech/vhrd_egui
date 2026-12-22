// The pages: control, groups, transport, window. ?page=, ?theme=light and ?design= pick what opens.
const url = new URLSearchParams(location.search), $ = (s) => document.querySelector(s);
const PAGES = { window: "In the app", control: "The control", groups: "Every group", transport: "Transport" };
let now = PAGES[url.get("page")] ? url.get("page") : "window", design = url.get("design") || "B", draws = [], decks = [];
if (url.get("theme") === "light") document.documentElement.classList.add("light");
const live = (host, deck, which) => { if (!decks.includes(deck)) decks.push(deck); draws.push(transport(host, deck, which)); };

const DESIGNS = {
  A: ["A · Strip", "The segmented control with a display. The line under the time is the session."],
  B: ["B · Ring", "Rewind, Play and Stop in the order of a player. The ring around Play is the session."],
  C: ["C · Tape", "Two reels turn as fast as playback, and backward on rewind. Their size is the position."],
};

function controlPage() {
  const demo = () => HEAD() + " " + seg([ch({ t: "Counts", on: 1 }, { t: "CCDF" }), tg({ t: "log x", on: 1 }, { t: "log y" })]);
  const st = (cls, o = {}) => ["", "vi", "vp"].map((v) => `<td class="${v}">${seg([ch({ t: "One", ...o.a, cls: o.where === "on" ? cls : "" , on: 1 }, { t: "Two", cls: o.where === "on" ? "" : cls, off: o.off }, { t: "Three" })])}</td>`).join("");
  const looks = ["head", "tools", "tree", "histogram", "comments"].map(img).join("");
  $("#main").innerHTML = `
  <h2>Today: one meaning, five looks</h2><p>Picked is white, a red outline, a red plate, a blue plate or a light blue plate, depending on the place.</p><div class="now">${looks}</div>
  <h2>One control</h2><p>One control holds everything about one subject. A short line parts segments that do the same kind of thing, a full line parts kinds.</p>
  <table><tr><th>Kind</th><th></th><th>What a click does</th><th>How it shows its state</th></tr>
  <tr><td>Choice</td><td>${seg([ch({ t: "Folded", on: 1 }, { t: "True time" })])}</td><td>Picks this one</td><td>A tinted segment with a red underline, which slides to the new one in 0.12 s</td></tr>
  <tr><td>Toggle</td><td>${seg([tg({ t: "log x", on: 1 }, { t: "log y" })])}</td><td>Turns this one on or off</td><td>The same tint and underline, one per segment, which fades</td></tr>
  <tr><td>Action</td><td>${seg([ac({ t: "Pause" }, { t: "Clear" })])}</td><td>Does it</td><td>Only a press; brighter text at rest</td></tr>
  <tr><td>Menu</td><td>${seg([mn({ t: "10 s" })])} ${seg([mn({ i: "gear", tip: "View settings" })])}</td><td>Opens a list or panel</td><td>A small caret; stays pressed while open</td></tr>
  <tr><td>Value</td><td>${seg([ac({ i: "prev", tip: "Less" }), vl({ t: "40 bins" }), ac({ i: "next", tip: "More" })])}</td><td>Drag or type</td><td>Digits in the mono font</td></tr></table>
  <h2>In a bar, and on its own</h2><p>In a bar the control has no edge: its segments are the bar's, as high as the bar, and only lines part them. The underline lies on the bar's lower edge. On its own, in a panel or a menu, it keeps the outline.</p>
  <table><tr><td>In a bar</td><td><div class="bar slice">${TOOLS()}${WIDTH()}<span>RAM 3%</span></div></td></tr><tr><td>On its own</td><td>${seg([ch({ t: "Folded", on: 1 }, { t: "True time" })])}</td></tr></table>
  <h2>Three marks for the picked segment</h2>
  <table><tr><th></th><th>1 · Tint and underline (recommended)</th><th>2 · Inverted</th><th>3 · Plate</th></tr>
  <tr><td>In use</td>${["", "vi", "vp"].map((v) => `<td class="${v}">${demo()}</td>`).join("")}</tr>
  <tr><td>In a bar</td>${["", "vi", "vp"].map((v) => `<td class="${v}"><div class="bar slice">${demo()}</div></td>`).join("")}</tr>
  <tr><td>At rest</td>${st("")}</tr><tr><td>Pointer over the second</td>${st("hover")}</tr><tr><td>Second pressed</td>${st("down")}</tr>
  <tr><td>Keyboard focus</td>${st("focus")}</tr><tr><td>Second off, with its reason</td>${st("", { off: "Select a time range first" })}</tr>
  <tr><td>Where it comes from</td><td><small>The lane menu mockup</small></td><td><small>The timeline head today</small></td><td><small>Segmented in the settings today</small></td></tr></table>
  <h2>Sizes</h2><table><tr><td>16 px</td><td>${RULER2()}</td><td>inside the timeline</td></tr><tr><td>20 px</td><td>${HEAD()}</td><td>panels and menus</td></tr><tr><td>24 px</td><td>${seg([ch({ t: "Desktop", on: 1 }, { t: "Brand" }, { t: "Fixed" })], 24)}</td><td>settings</td></tr><tr><td>The bar's height</td><td><div class="bar slice">${HEAD()}</div></td><td>in any bar</td></tr></table>
  <h2>Too little room</h2><p>Segments with a picture first lose their text. Then the choice becomes one menu segment that names what is picked. Nothing goes missing.</p>
  <div class="now">${seg([ch({ i: "left", t: "Dock left", on: 1 }, { i: "right", t: "Dock right" }, { i: "float", t: "Float" })])} → ${seg([ch({ i: "left", on: 1, tip: "Dock left" }, { i: "right", tip: "Dock right" }, { i: "float", tip: "Float" })])} → ${seg([mn({ i: "left", t: "Dock left" })])}</div>`;
}

const BARS = ["timeline head", "bottom bar", "toolbar", "tree header", "top bar", "tab strip"]; // places that are a bar
function groupsPage() {
  $("#main").innerHTML = GROUPS.map(([app, rows]) => `<h2>${app}</h2><table><tr><th style="width:210px">Group</th><th style="width:430px">Today</th><th>With the control</th></tr>${rows.map(([n, where, a, b, note]) =>
    `<tr><td>${n}<small>${where}</small></td><td><div class="now">${a}</div></td><td>${BARS.includes(where) && b.includes("seg") ? `<div class="bar slice ${where === "top bar" ? "tall" : ""}">${b}</div>` : `<div class="now">${b}</div>`}${note ? `<small style="margin-top:4px">${note}</small>` : ""}</td></tr>`).join("")}</table>`).join("") +
    `<h2>Stay as they are</h2><p>Answers of a dialog (Save, Discard, Cancel; Keep mine, Keep theirs): each ends the dialog, and the dangerous one must stand apart. Lists of many or changing entries (baud rate, author, tag). Single switches and check boxes in a settings row.</p>`;
}

function film(name, frames) { return `<div class="film"><span>${name}</span>${frames.map(([l, s]) => `<figure>${s}${l}</figure>`).join("")}</div>`; }
function transportPage() {
  const trio = Object.entries(DESIGNS).map(([k, [n, about]]) => `<div class="n">${n}<small>${about}</small></div><div class="big"><div class="bar slice"><span class="host" data-big="${k}"></span><span>Limit: stop</span></div></div>`).join("");
  const f = [0, 0.25, 0.5, 0.75, 1], ms = (v, t) => `${Math.round(v * t * 1000)} ms`;
  const ledAt = (b, k = 1) => svg(48, 48, `<circle r="${mix(4, 13, out(k))}" fill="none" stroke="var(--rec)" opacity="${k < 1 ? 0.9 * (1 - k) : 0}"/><circle r="${mix(6.6, 8.6, b)}" fill="var(--rec)" opacity="${mix(0.07, 0.22, b)}"/><circle r="${mix(5.4, 6.2, b)}" fill="var(--rec)" opacity="${mix(0.2, 0.42, b)}"/><circle r="4" fill="var(--rec)"/>`, "-14 -14 28 28");
  const ringAt = (s) => svg(48, 48, `<circle cx="14" cy="14" r="12" fill="var(--well)" stroke="var(--line2)" stroke-width="2.2"/><path d="${arc(14, 14, 12, 0, s)}" fill="none" stroke="var(--play)" stroke-width="2.2" stroke-linecap="round"/><g transform="translate(9.5 8)" fill="var(--ink)">${playIcon(0)}</g>`, "0 0 28 28");
  $("#main").innerHTML = `
  <h2>Three designs, one session</h2><p>All three show the same session: click any of them. Record opens Sources, so here it only shows as pressed; <button class="go" id="rec" style="margin:0;padding:3px 10px">Start recording</button> stands for Start in Sources.</p>
  <div class="trio">${trio}</div>
  <div class="opts">${cap("Playback light")}<span id="light">${seg([ch({ t: "Green", on: 1, tip: "In the transport, red then only means recording" }, { t: "White", tip: "The quietest" }, { t: "Red", tip: "As today: playing and recording look alike" })])}</span></div>
  <h2>Every state</h2><p>In the real size. Point at a hatched key for its reason. Record always keeps its width, so nothing moves when a recording starts.</p>
  <div class="states"><div></div>${Object.values(DESIGNS).map(([n]) => `<div class="h">${n}</div>`).join("")}${STATES.map(([n, s], i) => `<div class="n">${n}<small>${s}</small></div>${["A", "B", "C"].map((k) => `<div class="bar slice"><span class="host" data-state="${i}${k}"></span></div>`).join("")}`).join("")}</div>
  <h2>The animations, frame by frame</h2>
  ${film("Play to pause: each half of the triangle becomes a bar", f.map((t) => [ms(MOTION.morph, t), svg(36, 40, playIcon(out(t)), "-1 -1 12 14")]))}
  ${film("Recording starts: one ripple leaves the LED", f.map((t) => [ms(MOTION.ripple, t), ledAt(0.5, t)]))}
  ${film("While recording: the glow breathes, the core stays lit", f.map((t) => [ms(MOTION.breath, t), ledAt(0.5 - 0.5 * Math.cos(t * 2 * Math.PI))]))}
  ${film("Rewind: the arrow pulls back", f.map((t) => [ms(MOTION.rewind, t), svg(40, 40, `<rect y="1" width="1.7" height="10" fill="currentColor"/><polygon transform="translate(${-2.4 * Math.sin(Math.PI * t)} 0)" points="10,1 10,11 2.8,6" fill="currentColor"/>`, "-1 -1 13 14")]))}
  ${film("Rewind and Stop in B: the ring unwinds", f.map((t) => [ms(MOTION.rewind, t), ringAt(0.7 * (1 - out(t)))]))}
  <p>Stop takes 0.18 s back to where play began. With reduced motion the LED glows steadily, the reels stand, and everything else changes at once.</p>`;
  const one = new Deck({ sel: [3, 9] }); page.one = one;
  document.querySelectorAll("[data-big]").forEach((h) => live(h, one, h.dataset.big));
  document.querySelectorAll("[data-state]").forEach((h) => { const i = parseInt(h.dataset.state, 10); live(h, new Deck({ ...STATES[i][2] }), h.dataset.state.slice(-1)); });
  $("#rec").onclick = (e) => { one.record(one.rec !== "on"); e.target.textContent = one.rec === "on" ? "Stop recording" : "Start recording"; };
  $("#light").addEventListener("click", (e) => { const c = { Green: "var(--green)", White: "var(--ink)", Red: "var(--accent)" }[e.target.textContent]; if (c) document.documentElement.style.setProperty("--play", c); });
}

function windowPage() {
  const d = new Deck({ len: 12.45, pos: 4, from: 4 });
  $("#main").innerHTML = `
  <h2>Today</h2><div class="now">${img("head")}${img("ruler")}</div><img src="today/bar.png" alt="today's bottom bar" style="display:block;margin-top:8px">
  <h2>With the new controls</h2><p>Everything answers a click. Record opens Sources, where recording starts and stops. Playback works during a recording.</p>
  <div class="opts">${cap("Transport")}<span id="pick">${seg([ch(...Object.entries(DESIGNS).map(([k, [n, tip]]) => ({ t: n, tip, on: k === design })))])}</span></div>
  <div class="app"><div class="bar head">${HEAD()}<span>bench supply</span></div>
  <div class="body"><div class="src"><div><b style="font-weight:600">Sources</b>
    <label><input type="checkbox" checked> pw0 › plug.current</label><label><input type="checkbox" checked> pw0 › plug.voltage</label><label><input type="checkbox"> mic0</label><button class="go" id="start"></button></div></div>
    <div class="names"><div style="height:46px">session time<br>${RULER2()}</div><div style="height:132px">~ current</div><div style="height:92px;border:0">~ voltage</div></div><canvas></canvas></div>
  <div class="bar"><span id="tp" class="host"></span><span>Limit: stop</span><span class="gap"></span>${TOOLS()}${WIDTH()}<span>RAM 3%</span><span class="num">4.2 MiB</span></div></div>`;
  const pick = () => { draws = []; live($("#tp"), d, design); draws.push(paint); };
  const start = $("#start"), src = $(".app .src"), cv = $(".app canvas");
  start.onclick = () => d.record(d.rec !== "on");
  $("#pick").addEventListener("click", (e) => { const k = e.target.textContent?.[0]; if (DESIGNS[k]) { design = k; pick(); } });
  function paint() {
    src.classList.toggle("open", d.sources);
    const picked = src.querySelectorAll("input:checked").length, on = d.rec === "on";
    start.textContent = on ? "Stop" : "Record"; start.disabled = !on && !picked; start.title = start.disabled ? "Tick a source first" : "";
    const w = cv.clientWidth, h = 270, r = devicePixelRatio || 1; if (cv.width !== Math.round(w * r)) { cv.width = Math.round(w * r); cv.height = h * r; }
    const g = cv.getContext("2d"), css = getComputedStyle(document.documentElement), c = (n) => css.getPropertyValue(n).trim(); g.setTransform(r, 0, 0, r, 0, 0); g.clearRect(0, 0, w, h);
    const span = 16, t0 = Math.max(0, d.shown - span * 0.85), x = (t) => ((t - t0) / span) * w; // the window follows the playhead
    g.fillStyle = c("--surface"); g.fillRect(0, 0, w, 46); g.strokeStyle = c("--line"); g.fillStyle = c("--ink3"); g.font = "11px Mono, monospace"; g.lineWidth = 1;
    for (let t = Math.ceil(t0 * 5) / 5; t < t0 + span; t += 0.2) { const whole = Math.abs(t - Math.round(t)) < 0.01, X = Math.round(x(t)) + 0.5; g.beginPath(); g.moveTo(X, 46); g.lineTo(X, whole ? 32 : 40); g.stroke(); if (whole && Math.round(t) % 2 === 0) g.fillText(`${Math.round(t)} s`, X + 3, 28); }
    for (const y of [46, 178]) { g.beginPath(); g.moveTo(0, y + 0.5); g.lineTo(w, y + 0.5); g.stroke(); }
    if (d.sel) { g.fillStyle = c("--wash"); g.fillRect(x(d.sel[0]), 0, x(d.sel[1]) - x(d.sel[0]), h); }
    const end = Math.min(w, x(d.len)); g.strokeStyle = c("--blue"); g.lineWidth = 1.2; g.beginPath();
    for (let X = 0; X < end; X++) { const t = t0 + (X / w) * span, y = 112 - 38 * Math.sin(t * 2.1) * (0.6 + 0.4 * Math.sin(t * 0.37)) - 7 * Math.sin(t * 23); X ? g.lineTo(X, y) : g.moveTo(X, y); } g.stroke();
    g.strokeStyle = c("--green"); g.beginPath(); for (let X = 0; X < end; X++) { const t = t0 + (X / w) * span, y = 224 - (Math.sin(t * 1.3) + Math.sin(t * 3.1) > 0 ? 24 : -24); X ? g.lineTo(X, y) : g.moveTo(X, y); } g.stroke();
    if (on) { g.strokeStyle = c("--rec"); g.setLineDash([3, 3]); g.beginPath(); g.moveTo(end, 46); g.lineTo(end, h); g.stroke(); g.setLineDash([]); }
    const X = x(d.shown); g.strokeStyle = g.fillStyle = c("--ink"); g.beginPath(); g.moveTo(X, 40); g.lineTo(X, h); g.stroke(); g.beginPath(); g.moveTo(X - 5, 34); g.lineTo(X + 5, 34); g.lineTo(X, 42); g.fill();
  }
  pick();
}

function show(p) {
  now = p; draws = []; decks = [];
  ({ control: controlPage, groups: groupsPage, transport: transportPage, window: windowPage })[p]();
  $("#nav").innerHTML = Object.entries(PAGES).map(([k, t]) => `<button data-p="${k}" class="${k === now ? "on" : ""}">${t}</button>`).join("") +
    `<i></i><button data-o="slow" class="${page.slow > 1 ? "on" : ""}">Slow motion</button><button data-o="still" class="${page.still ? "on" : ""}">Reduced motion</button><button data-o="light">Light / dark</button>`;
  place(); document.fonts.ready.then(() => place());
}
$("#nav").addEventListener("click", (e) => {
  const { p, o } = e.target.dataset;
  if (p) return show(p);
  if (o === "slow") page.slow = page.slow > 1 ? 1 : 4;
  if (o === "still") page.still = !page.still;
  if (o === "light") document.documentElement.classList.toggle("light");
  if (o === "slow" || o === "still") e.target.classList.toggle("on");
});
document.addEventListener("mousemove", (e) => {
  const t = e.target.closest?.("[data-tip]"), box = $("#tip");
  if (!t || !(t.dataset.tip || t.dataset.why)) { box.style.display = "none"; return; }
  box.textContent = t.dataset.tip; if (t.dataset.why) { const w = document.createElement("em"); w.textContent = "Off: " + t.dataset.why; box.append(w); }
  box.style.display = "block";
  box.style.left = Math.min(e.clientX + 12, innerWidth - box.offsetWidth - 8) + "px"; box.style.top = (e.clientY + 20 + box.offsetHeight > innerHeight ? e.clientY - box.offsetHeight - 10 : e.clientY + 18) + "px";
});
show(now);
let last = performance.now();
requestAnimationFrame(function loop(t) { const dt = Math.max(0, (t - last) / 1000); last = t; decks.forEach((d) => d.step(dt)); draws.forEach((f) => f()); requestAnimationFrame(loop); });
