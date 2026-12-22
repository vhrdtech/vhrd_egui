// The transport: one simulated session (Deck) and three designs that draw it.
const MOTION = { morph: 0.18, glide: 0.18, rewind: 0.35, breath: 1.6, ripple: 0.5, press: 0.12 };
const page = { slow: 1, still: matchMedia("(prefers-reduced-motion: reduce)").matches };
const out = (t) => 1 - (1 - Math.min(1, Math.max(0, t))) ** 3; // out-cubic, the theme's easing
const mix = (a, b, t) => a + (b - a) * t;
const secs = (s) => { const v = Math.max(0, s), m = Math.floor(v / 60); return `${m}:${(v - m * 60).toFixed(3).padStart(6, "0")}`; };
const short = (s) => { const v = Math.max(0, s), m = Math.floor(v / 60); return `${m}:${(v - m * 60).toFixed(1).padStart(4, "0")}`; };

class Deck {
  constructor(o = {}) {
    Object.assign(this, { rec: "off", sources: false, play: "stop", pos: 4, len: 12.45, from: 4, speed: 1, loop: false, sel: [3, 9], recFrom: 0, freeze: false }, o);
    this.shown = this.pos; this.move = null; this.morph = this.play === "play" ? 1 : 0; this.angle = 0; this.kick = -9; this.nudge = -9; this.t = 0;
  }
  get live() { return this.rec === "on" && this.play === "stop"; }
  why(k) {
    if (k === "rec") return "";
    if (this.len <= 0) return "The session holds nothing yet: record, or open a file";
    if (k === "stop" && this.play === "stop") return "Nothing has played from the playhead yet";
    if (k === "rewind" && this.pos <= 0) return "The playhead is at the start";
    if (k === "loop" && !this.sel) return "Select a time range on the timeline first";
    return "";
  }
  glide(to, dur) { this.move = page.still ? null : { a: this.shown, b: to, t: 0, dur }; this.pos = to; if (page.still) this.shown = to; }
  press(k) {
    if (this.why(k)) return;
    if (k === "rec") this.sources = !this.sources;
    if (k === "play") {
      if (this.play === "play") this.play = "pause";
      else { if (this.play === "stop") { if (this.pos >= this.len - 0.05 || this.live) this.pos = this.shown = this.sel ? this.sel[0] : 0; this.from = this.pos; } this.play = "play"; }
    }
    if (k === "stop") { this.play = "stop"; this.glide(this.rec === "on" ? this.len : this.from, MOTION.glide); }
    if (k === "rewind") { this.nudge = this.t; if (this.play === "stop") { this.from = 0; if (this.rec === "on") this.play = "pause"; } this.glide(0, MOTION.rewind); }
    if (k === "loop") this.loop = !this.loop;
    if (k === "speed") { const all = [1, 2, 4, 8, -1]; this.speed = all[(all.indexOf(this.speed) + 1) % all.length]; }
  }
  record(on) { if (on) { this.rec = "on"; this.kick = this.t; this.recFrom = this.len; if (this.play === "stop") this.pos = this.shown = this.len; } else { this.rec = "off"; if (this.play === "stop") this.from = this.pos; } }
  step(real) {
    const dt = Math.min(real, 0.1) / page.slow;
    this.t += dt;
    if (this.rec === "on" && !this.freeze) { this.len += dt; if (this.play === "stop" && !this.move) this.pos = this.shown = this.len; }
    if (this.play === "play" && !this.move) {
      if (!this.freeze || this.loop) this.pos += dt * this.speed;
      if (this.freeze && !this.loop) this.pos = this.freeze + ((this.pos + dt * this.speed - this.freeze + 60) % 3);
      if (this.loop && this.sel && this.pos >= this.sel[1]) { this.pos = this.sel[0]; }
      if (this.pos >= this.len) { this.pos = this.len; if (this.rec !== "on") this.play = "pause"; }
      if (this.pos < 0) { this.pos = 0; this.play = "pause"; }
      this.shown = this.pos;
    }
    const before = this.shown;
    if (this.move) { this.move.t += dt; const m = this.move; this.shown = mix(m.a, m.b, out(m.t / m.dur)); if (m.t >= m.dur) { this.shown = m.b; this.move = null; } }
    const goal = this.play === "play" ? 1 : 0, way = page.still ? 1 : dt / MOTION.morph;
    this.morph = goal > this.morph ? Math.min(goal, this.morph + way) : Math.max(goal, this.morph - way);
    if (!page.still) {
      if (this.move) this.angle += (this.shown - before) * 160;
      else if (this.play === "play") this.angle += dt * 150 * Math.sign(this.speed) * Math.min(4, Math.sqrt(Math.abs(this.speed)) + 0.2);
      else if (this.live) this.angle += dt * 150;
    }
  }
}

// ---- pictures ----
const lerpPts = (a, b, t) => a.map((p, i) => `${mix(p[0], b[i][0], t).toFixed(2)},${mix(p[1], b[i][1], t).toFixed(2)}`).join(" ");
// Play cut in two halves; each half turns into one bar of pause.
const HALF = [[[[0, 0], [5, 3], [5, 9], [0, 12]], [[0.5, 0.5], [3.7, 0.5], [3.7, 11.5], [0.5, 11.5]]], [[[5, 3], [10, 6], [10, 6], [5, 9]], [[6.3, 0.5], [9.5, 0.5], [9.5, 11.5], [6.3, 11.5]]]];
const morphs = (t) => HALF.map(([a, b]) => lerpPts(a, b, t));
const playIcon = (t) => morphs(t).map((p) => `<polygon points="${p}" fill="currentColor" stroke="currentColor" stroke-width=".4" stroke-linejoin="round"/>`).join("");
const LED = '<g class="led"><circle class="rip" r="4" fill="none" stroke="var(--rec)" stroke-width="1" opacity="0"/><circle class="h2" r="7.6"/><circle class="h1" r="5.8"/><circle class="core" r="4"/></g>';
// The LED of ve_dash's StatusLight: the core, a halo at 25 % and a wider one at 12 %. Recording breathes the halo only.
function led(g, d) {
  const [rip, h2, h1, core] = g.children, on = d.rec === "on", other = d.rec === "other";
  const b = on && !page.still ? 0.5 - 0.5 * Math.cos((d.t / MOTION.breath) * 2 * Math.PI) : 0.5;
  h2.setAttribute("fill", "var(--rec)"); h1.setAttribute("fill", "var(--rec)");
  h2.setAttribute("opacity", on ? mix(0.07, 0.22, b) : 0); h1.setAttribute("opacity", on ? mix(0.2, 0.42, b) : 0);
  h2.setAttribute("r", mix(6.6, 8.6, b)); h1.setAttribute("r", mix(5.4, 6.2, b));
  core.setAttribute("fill", on ? "var(--rec)" : other ? "none" : "var(--ink3)");
  core.setAttribute("stroke", other ? "var(--rec)" : "none"); core.setAttribute("stroke-width", 1.4); core.setAttribute("r", other ? 3.4 : 4);
  const k = page.still ? 1 : (d.t - d.kick) / MOTION.ripple;
  rip.setAttribute("opacity", k < 1 ? 0.9 * (1 - k) : 0); rip.setAttribute("r", mix(4, 13, out(k)));
}
const svg = (w, h, inner, box = `0 0 ${w} ${h}`) => `<svg width="${w}" height="${h}" viewBox="${box}">${inner}</svg>`;
const REWIND = '<g class="rw"><rect x="0" y="1" width="1.7" height="10" fill="currentColor"/><polygon class="tri" points="10,1 10,11 2.8,6" fill="currentColor"/></g>';
const LOOP = '<path d="M2 7V5.500A2.5 2.5 0 0 1 4.5 3H11M9 1l2.2 2L9 5M12 7v1.500A2.5 2.5 0 0 1 9.5 11H3M5 13l-2.2-2L5 9" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"/>';
const arc = (cx, cy, r, a, b) => {
  const f = (t) => [cx + r * Math.sin(t * 2 * Math.PI), cy - r * Math.cos(t * 2 * Math.PI)].map((v) => v.toFixed(2)).join(" ");
  const z = Math.min(b, a + 0.9999); return z <= a ? "" : `M${f(a)}A${r} ${r} 0 ${z - a > 0.5 ? 1 : 0} 1 ${f(z)}`;
};

const TIPS = {
  rec: (d) => d.rec === "on" ? "This project records. Opens or closes Sources, where Stop ends it" : d.rec === "other" ? "Another open project records: show its tab to stop it. Opens or closes Sources" : "Nothing records. Opens or closes Sources: tick what to record and start",
  play: (d) => (d.play === "play" ? "Pause playback" : "Play from the playhead") + (d.rec === "on" ? "; the recording goes on" : ""),
  stop: () => "Stop playback and put the playhead back where play began; a recording goes on",
  rewind: () => "Rewind to the start; play goes on from there", loop: (d) => d.loop ? "Looping the selection. Click to stop looping" : "Loop the selection",
  speed: () => "Playback speed. In the app this opens the list; here a click takes the next",
};

function transport(host, d, design) {
  const k = (n, inner, cls = "") => `<div class="k ${n} ${cls}" data-k="${n}" tabindex="0">${inner}</div>`;
  const rec = k("rec", svg(16, 18, LED, "-8 -9 16 18") + '<span class="t"></span>');
  const flat = k("play", svg(10, 12, playIcon(0)));
  const ring = k("play", svg(28, 28, '<circle cx="14" cy="14" r="13.5" fill="var(--surface)"/><circle class="tr" cx="14" cy="14" r="12" fill="var(--well)" stroke="var(--line2)" stroke-width="2.2"/><path class="lp" fill="none" stroke="var(--blue)" stroke-width="2.2" opacity=".6"/><path class="ps" fill="none" stroke="var(--play)" stroke-width="2.2" stroke-linecap="round"/><g transform="translate(9.5 8)">' + playIcon(0) + "</g>"));
  const stop = k("stop", svg(10, 10, '<rect class="sq" width="10" height="10" rx="1" fill="currentColor"/>')), rw = k("rewind", svg(11, 12, REWIND)), lp = k("loop", svg(14, 14, LOOP)), sp = k("speed", `<span class="v"></span>${CARET}`);
  const disp = `<div class="disp"><span class="tx"></span><div class="ln"><i class="sofar"></i><i class="loop"></i><i class="done"></i><i class="live"></i></div></div>`;
  const spokes = '<circle r="2.2" fill="var(--bg)"/><path d="M0-2.200V-4.600M1.9 1.1 4 2.300M-1.9 1.1-4 2.3" stroke="var(--bg)" stroke-width="1.5"/>';
  const reels = `<div class="win">${svg(78, 22, `<path class="tape" fill="none" stroke="var(--ink3)" stroke-width="1"/><circle class="r1" cx="16" cy="11" fill="var(--line2)"/><circle class="r2" cx="62" cy="11" fill="var(--line2)"/><g class="s1"><circle r="5" fill="var(--ink3)"/>${spokes}</g><g class="s2"><circle r="5" fill="var(--ink3)"/>${spokes}</g><rect class="hd" x="36.5" y="15" width="5" height="4" rx="1"/>`)}</div>`;
  host.innerHTML = { A: `<div class="tp tpA"><div class="box">${rec}${flat}${stop}${rw}${lp}${sp}${disp}</div></div>`,
    B: `<div class="tp tpB">${rec}<div class="box">${rw}${ring}${stop}${lp}${sp}${disp}</div></div>`,
    C: `<div class="tp tpC"><div class="box">${rec}${reels}${rw}${flat}${stop}${lp}${sp}${disp}</div></div>` }[design];
  const q = (s) => host.querySelector(s), keys = [...host.querySelectorAll(".k")];
  host.onclick = (e) => { const b = e.target.closest(".k"); if (b) { d.press(b.dataset.k); d.changed?.(); } };
  const poly = [...q(".play").querySelectorAll("polygon")];
  return () => {
    for (const b of keys) {
      const n = b.dataset.k, why = d.why(n);
      b.classList.toggle("off", !!why); b.dataset.tip = TIPS[n](d); if (why) b.dataset.why = why; else delete b.dataset.why;
    }
    q(".tp").classList.toggle("still", page.still);
    const r = q(".rec"); r.classList.toggle("going", d.rec === "on"); r.classList.toggle("open", d.sources);
    r.querySelector(".t").textContent = d.rec === "on" ? short(d.len - d.recFrom) : "Record"; led(r.querySelector(".led"), d);
    morphs(out(d.morph)).forEach((p, i) => poly[i].setAttribute("points", p));
    q(".play").classList.toggle("lit", d.play === "play"); q(".play").style.color = design === "B" && d.play === "play" ? "var(--ink)" : "";
    q(".loop.k").classList.toggle("lit", d.loop); q(".speed .v").textContent = `${d.speed < 0 ? "−" : ""}${Math.abs(d.speed)}×`; q(".speed").classList.toggle("lit", d.speed !== 1 && d.len > 0);
    const nd = page.still ? 1 : (d.t - d.nudge) / MOTION.rewind, pull = nd < 1 ? Math.sin(Math.PI * nd) : 0;
    q(".rw .tri").setAttribute("transform", `translate(${(-2.4 * pull).toFixed(2)} 0)`);
    const share = d.len > 0 ? Math.min(1, d.shown / d.len) : 0, sel = d.sel && d.len > 0 && d.loop ? d.sel.map((v) => Math.min(1, v / d.len)) : null;
    q(".tx").innerHTML = d.len <= 0 ? '<span class="off-text">nothing recorded</span>' : d.live ? `<b>${secs(d.len)}</b> · live` : `<b>${secs(d.shown)}</b> / ${secs(d.len)}`;
    q(".sofar").style.width = d.len > 0 ? "100%" : 0; q(".done").style.width = d.live ? 0 : share * 100 + "%";
    q(".live").style.display = d.rec === "on" ? "" : "none";
    const l = q(".ln .loop"); l.style.display = sel ? "" : "none"; if (sel) { l.style.left = sel[0] * 100 + "%"; l.style.width = (sel[1] - sel[0]) * 100 + "%"; }
    if (design === "B") { q(".ps").setAttribute("d", d.live ? "" : arc(14, 14, 12, 0, share)); q(".lp").setAttribute("d", sel ? arc(14, 14, 12, sel[0], sel[1]) : ""); }
    if (design === "C") {
      const area = (f) => Math.sqrt(mix(36, 96, f)), full = d.live ? 0.5 : share, a = area(1 - full), b = area(full), none = d.len <= 0;
      q(".r1").setAttribute("r", none ? 6 : a); q(".r2").setAttribute("r", none ? 6 : b);
      q(".tape").setAttribute("d", none ? "" : `M16 ${11 + a}L36 18.500H42L62 ${11 + b}`);
      q(".s1").setAttribute("transform", `translate(16 11) rotate(${(d.angle * 7 / a).toFixed(1)})`); q(".s2").setAttribute("transform", `translate(62 11) rotate(${(d.angle * 7 / b).toFixed(1)})`);
      q(".hd").setAttribute("fill", d.live ? "var(--rec)" : d.play === "play" ? "var(--play)" : "var(--line2)");
    }
  };
}

// Every state of the widget, as a deck that stays in it.
const STATES = [
  ["Empty", "nothing recorded, nothing open", { len: 0, pos: 0, sel: null }],
  ["Stopped", "nothing records", {}],
  ["Stopped, no selection", "loop needs one", { sel: null, pos: 0 }],
  ["Playing", "", { play: "play", freeze: 4 }],
  ["Paused", "stop and rewind work", { play: "pause", pos: 6.2 }],
  ["Looping the selection", "", { play: "play", loop: true, pos: 5, freeze: 3 }],
  ["Playing backward", "speed other than 1× is lit", { play: "play", speed: -1, freeze: 4 }],
  ["Sources open", "Record is pressed, nothing records", { sources: true }],
  ["Recording", "the playhead follows live data", { rec: "on", recFrom: 4.2 }],
  ["Recording, Sources open", "", { rec: "on", recFrom: 4.2, sources: true }],
  ["Recording and playing", "an earlier part plays", { rec: "on", recFrom: 4.2, play: "play", freeze: 3 }],
  ["Recording, playback paused", "", { rec: "on", recFrom: 4.2, play: "pause", pos: 5.1 }],
  ["Another project records", "a hollow red LED without glow", { rec: "other" }],
];
