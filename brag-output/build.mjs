// Generates brag-output/{speed,refactor,ci}/composition/index.html from one shared look.
// Usage: node build.mjs <brag-output dir>
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const OUT = process.argv[2];
const HERE = dirname(fileURLToPath(import.meta.url));
const CW = 18; // IBM Plex Mono advance at 30px (0.6em)

const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const W = (s) => s.split(" ").map((w) => `<span class="w">${w}</span>`).join(" ");
const scene = (id, start, end, body) =>
  `<section id="${id}" class="clip scene" data-start="${start}" data-duration="${(end - start).toFixed(2)}" data-track-index="1"><div id="${id}-in" class="in">${body}</div></section>`;
const term = (id, cmd, lines) => `
  <div class="term" id="${id}-term">
    <div class="bar"><i></i><i></i><i></i></div>
    <div class="body">
      <div class="ln"><span class="ps">$</span> <span class="cmdwrap"><span id="${id}-cmd" class="cmd">${esc(cmd)}</span><span id="${id}-cur" class="cur"></span></span></div>
      ${lines.map((l, i) => `<div class="ln out" id="${id}-o${i}">${l || "&nbsp;"}</div>`).join("\n      ")}
    </div>
  </div>`;
const outro = (id, tag, sub) => `
  <div class="col center">
    <div class="mark" id="${id}-mark">same<span class="a">same</span></div>
    <div class="tag" id="${id}-tag">${W(tag)}</div>
    <div class="cta" id="${id}-cta"><span class="ps">$</span> ${esc(sub)}</div>
  </div>`;

let sfxN = 0;
const sfx = (file, t, vol = 0.6, dur = 1.2) =>
  `<audio id="sfx${++sfxN}" class="clip" data-start="${t.toFixed(2)}" data-duration="${dur}" data-track-index="${10 + sfxN}" data-volume="${vol}" src="assets/sfx/${file}"></audio>`;
const keys = (t0, d, n = 6) =>
  Array.from({ length: n }, (_, i) => sfx(`keypress-00${(i % 6) + 1}.wav`, t0 + (d * i) / n, 0.35, 0.25)).join("\n");
const hit = (t, i = 1) => sfx(`impactSoft_medium_00${i}.ogg`, t, 0.6);

// Shared timeline helpers, emitted into every page.
const LIB = `
const tl = gsap.timeline({ paused: true });
const CW = ${CW};
const words = (sel, t, gap = 0.075) => tl.fromTo(sel + " .w", { opacity: 0, filter: "blur(6px)" }, { opacity: 1, filter: "blur(0px)", duration: 0.16, stagger: gap, ease: "power2.out" }, t);
const land = (sel, t, o = {}) => tl.fromTo(sel, { opacity: 0, y: o.y ?? 36, x: o.x ?? 0, scale: o.s ?? 1, filter: "blur(10px)" }, { opacity: 1, y: 0, x: 0, scale: 1, filter: "blur(0px)", duration: o.d ?? 0.55, stagger: o.stagger ?? 0, ease: "expo.out" }, t);
const show = (sel, t) => tl.fromTo(sel, { opacity: 0 }, { opacity: 1, duration: 0.02 }, t);
const out = (id, t) => tl.to("#" + id + "-in", { opacity: 0, filter: "blur(8px)", duration: 0.2, ease: "power2.in" }, t - 0.2);
const type = (id, n, t, d) => {
  tl.fromTo("#" + id + "-cmd", { clipPath: "inset(0 100% 0 0)" }, { clipPath: "inset(0 0% 0 0)", duration: d, ease: "steps(" + n + ")" }, t);
  tl.fromTo("#" + id + "-cur", { x: 0 }, { x: n * CW, duration: d, ease: "steps(" + n + ")" }, t);
  tl.to("#" + id + "-cur", { opacity: 0, duration: 0.02 }, t + d + 0.18);
};
const glowAt = (rms, total) => {
  // audio-reactive: ground glow breathes with the bed's RMS (smoothed), nothing else pulses
  const g = document.getElementById("glow"), p = { f: 0 };
  tl.to(p, { f: total * 30, duration: total, ease: "none", onUpdate() {
    const i = Math.min(rms.length - 1, Math.round(p.f));
    const v = (rms[Math.max(0, i - 1)] + rms[i] + rms[Math.min(rms.length - 1, i + 1)]) / 3;
    g.style.opacity = (0.35 + 0.5 * v).toFixed(3);
  } }, 0);
};
`;

const CSS = `
:root { --ground:#0e1013; --panel:#161a20; --line:#2a313b; --ink:#ece9e1; --dim:#9aa1ab; --accent:#ffb224; --ok:#4ade80; --bad:#ff7b72;
  --font-display:"Archivo Black",sans-serif; --font-mono:"IBM Plex Mono",monospace; }
* { margin:0; padding:0; box-sizing:border-box; }
html, body { width:1920px; height:1080px; overflow:hidden; background:var(--ground); }
#root { position:relative; width:1920px; height:1080px; color:var(--ink); font-family:var(--font-mono); }
#bg { position:absolute; inset:0; background:var(--ground); }
#glow { position:absolute; inset:0; background:radial-gradient(ellipse 900px 520px at 50% 108%, rgba(255,178,36,.34), rgba(255,178,36,0) 70%); }
.scene { position:absolute; inset:0; }
.in { position:absolute; inset:0; display:flex; align-items:center; justify-content:center; padding:96px; }
.col { display:flex; flex-direction:column; gap:36px; width:100%; }
.center { align-items:center; text-align:center; }
.hook { font-family:var(--font-display); font-size:104px; line-height:1.08; letter-spacing:-.02em; text-align:center; max-width:1560px; }
.hook .a, .big .a, .mark .a { color:var(--accent); }
.term { text-align:left; width:1560px; background:var(--panel); border:2px solid var(--line); border-radius:18px; overflow:hidden; }
.bar { height:52px; background:#1d222a; display:flex; align-items:center; gap:12px; padding:0 22px; }
.bar i { width:15px; height:15px; border-radius:50%; background:#3a424e; }
.body { padding:34px 46px 40px; font-size:30px; line-height:1.55; }
.ln { white-space:pre; }
.ps { color:var(--accent); }
.cmdwrap { position:relative; display:inline-block; }
.cur { position:absolute; left:0; top:7px; width:${CW}px; height:36px; background:var(--accent); }
.out { color:var(--dim); }
.out b { color:var(--ink); font-weight:600; }
.out .a { color:var(--accent); font-weight:600; }
.out .bad { color:var(--bad); font-weight:600; }
.mark { font-family:var(--font-display); font-size:190px; letter-spacing:-.03em; line-height:1; }
.tag { font-size:46px; color:var(--ink); }
.cta { font-size:34px; color:var(--dim); border:2px solid var(--line); border-radius:14px; padding:18px 34px; background:var(--panel); }
.big { font-family:var(--font-display); font-size:150px; line-height:1; letter-spacing:-.02em; }
.sub { font-size:38px; color:var(--dim); line-height:1.4; }
.sub b { color:var(--ink); font-weight:600; }
.kicker { font-size:30px; color:var(--dim); letter-spacing:.08em; text-transform:uppercase; }
`;

// ───────────────────────── video 1: speed ─────────────────────────
const speed = () => {
  const T = 22.5, cmd = "samesame -m 25 -g '**/*.ts'";
  const html = [
    scene("s1", 0, 3.55, `<h1 class="hook" id="s1-h">${W("How much of your repo is the")} <span class="w a">same</span> <span class="w a">code</span> <span class="w a">twice?</span></h1>`),
    scene("s2", 3.55, 10.38, `<div class="col" style="align-items:center;gap:30px">
      <div class="trow"><div class="kicker" id="s2-k">11,767 TypeScript files · 2.25M lines</div><div class="timer" id="s2-timer"><span id="s2-t">0.00</span><small>s</small></div></div>
      ${term("s2", cmd, [
        "Found 11767 files to analyze",
        "Loaded 11767 text files",
        "Found 575 duplicate groups",
        "",
        `Summary: <b id="s2-n1">11767 files</b> analyzed, <b id="s2-n2">575 duplicate groups</b> (<b id="s2-n3">61757 duplicated lines</b>)`,
      ])}
      <div class="sub" id="s2-rt">That was <b>real time</b>.</div></div>`),
    scene("s3", 10.38, 15.82, `<div class="stats">
      <div class="stat" id="s3-a"><div class="big">11,767</div><div class="sub">files scanned</div></div>
      <div class="stat" id="s3-b"><div class="big">2.25M</div><div class="sub">lines of TypeScript</div></div>
      <div class="stat" id="s3-c"><div class="big"><span class="a">0.64s</span></div><div class="sub">wall-clock</div></div></div>`),
    scene("s4", 15.82, 18.55, `<div class="col center"><h1 class="hook" id="s4-h">${W("Rolling hash.")}<br>${W("One")} <span class="w a">linear</span> ${W("pass.")}</h1>
      <div class="sub" id="s4-s">xxh3 line hashes · parallel I/O with rayon</div></div>`),
    scene("s5", 18.55, T, outro("s5", "Find the code you wrote twice.", "samesame -d . -m 8")),
  ].join("\n");
  const css = `
.trow { width:1560px; display:flex; justify-content:space-between; align-items:flex-end; }
.timer { font-family:var(--font-display); font-size:150px; line-height:.9; color:var(--ink); }
.timer small { font-size:70px; margin-left:8px; }
.stats { display:flex; gap:90px; align-items:flex-end; }
.stat { display:flex; flex-direction:column; gap:22px; align-items:flex-start; }`;
  const js = `
words("#s1-h", 0.27); out("s1", 3.55);
land("#s2-term", 3.55, { y: 60 }); land("#s2-k", 3.7, { y: 0 }); land("#s2-timer", 3.7, { y: 0 });
type("s2", ${cmd.length}, 3.9, 1.1);
// stopwatch runs 0.64s of real time: the measured wall-clock of the scan
const sw = { v: 0 }, swEl = document.getElementById("s2-t");
tl.fromTo(sw, { v: 0 }, { v: 0.64, duration: 0.64, ease: "none", onUpdate() { swEl.textContent = sw.v.toFixed(2); } }, 5.19);
show("#s2-o0", 5.3); show("#s2-o1", 5.5); show("#s2-o2", 5.74); show("#s2-o3", 5.8); show("#s2-o4", 5.83);
tl.fromTo("#s2-timer", { color: "#ece9e1" }, { color: "#ffb224", duration: 0.15 }, 5.83);
land("#s2-rt", 6.82, { y: 20 }); // beat-grid: 6.82
// beat-grid (every other beat, readable): 7.79, 8.73, 9.83
["#s2-n1", "#s2-n2", "#s2-n3"].forEach((s, i) => tl.fromTo(s, { color: "#ece9e1" }, { color: "#ffb224", duration: 0.2 }, [7.79, 8.73, 9.4][i]));
out("s2", 10.38);
// beat-grid (every other beat): stat 1 at 10.93, stat 2 at 12.02, stat 3 at 13.11
land("#s3-a", 10.5, { y: 50 }); land("#s3-b", 11.47, { y: 50 }); land("#s3-c", 12.56, { y: 50, s: 1.15 });
out("s3", 15.82);
words("#s4-h", 15.82); land("#s4-s", 16.1, { y: 16 }); out("s4", 18.55); // beat-locked: 15.82s
land("#s5-mark", 18.55, { y: 0, s: 1.12, d: 0.6 }); words("#s5-tag", 19.1); land("#s5-cta", 19.9, { y: 20 }); // beat-locked: 18.55s
`;
  const audio = [keys(3.9, 1.1), sfx("click_003.ogg", 5.17, 0.7), hit(5.83, 1), hit(10.5, 2), hit(12.56, 4), hit(15.82, 1), sfx("impactBell_heavy_000.ogg", 18.55, 0.55)].join("\n");
  return { T, html, css, js, audio };
};

// ───────────────────────── video 2: refactor ─────────────────────────
const CODE = [
  "let shared: Vec<u64> = vec![10, 20, 30, 40, 50];",
  "let mut all_blocks: Vec<BlockDescriptor> = Vec::new();",
  "all_blocks.extend(compute_rolling_hashes(&shared, 0, 5));",
  "all_blocks.extend(compute_rolling_hashes(&shared, 1, 5));",
  "all_blocks.extend(compute_rolling_hashes(&shared, 2, 5));",
  "",
  "let (groups, _skipped) = group_blocks(all_blocks);",
];
const panel = (id, first) => `<div class="pane" id="${id}" data-layout-allow-overlap><div class="phead">src/rolling_hash.rs <span class="a">lines ${first}-${first + 6}</span></div>
  <div class="pcode" data-layout-ignore>${CODE.map((l, i) => `<div class="cl"><span class="no">${first + i}</span><span class="tx">${esc(l) || " "}</span></div>`).join("")}</div></div>`;
const refactor = () => {
  const T = 22.2, cmd = `samesame -g "**/*.rs" -m 6 -v`;
  const html = [
    scene("s1", 0, 3.7, `<h1 class="hook"><span id="s1-a">${W("You fixed the bug.")}</span><br><span id="s1-b">${W("Did you fix its")} <span class="w a">copy?</span></span></h1>`),
    scene("s2", 3.7, 8.44, term("s2", cmd, [
      "Found 15 duplicate groups",
      "",
      `<b>7 lines duplicated</b> across 1 file (2 locations):`,
      `  src/rolling_hash.rs  <span class="a">lines 656-662</span>`,
      `  src/rolling_hash.rs  <span class="a">lines 984-990</span>`,
    ])),
    scene("s3", 8.44, 15.28, `<div class="col center" style="gap:44px">
      <div class="stage"><div class="panes">${panel("s3-l", 656)}${panel("s3-r", 984)}</div>
        <div class="msg" id="s3-m1"><span class="a">7</span> identical lines</div>
        <div class="msg" id="s3-m2">Extract it <span class="a">once.</span></div></div></div>`),
    scene("s4", 15.28, 18.44, `<div class="col center"><div class="big" id="s4-b"><span class="a">15</span> duplicate groups</div>
      <div class="sub" id="s4-s"><b>195 duplicated lines.</b> Longest first.</div></div>`),
    scene("s5", 18.44, T, outro("s5", "Find it once. Fix it once.", "samesame -d . -m 6 -v")),
  ].join("\n");
  const css = `
.stage { position:relative; width:1700px; height:560px; }
.panes { position:absolute; left:0; top:0; display:flex; gap:40px; }
.pane { width:830px; background:var(--panel); border:2px solid var(--line); border-radius:16px; overflow:hidden; }
.phead { padding:16px 26px; background:#1d222a; font-size:28px; color:var(--dim); }
.phead .a { color:var(--accent); }
.pcode { padding:20px 0; font-size:22px; line-height:1.7; white-space:pre; }
.cl { display:flex; padding:0 22px; }
.no { width:62px; color:var(--dim); flex:none; }
.tx { color:var(--dim); }
.msg { position:absolute; left:0; right:0; top:440px; text-align:center; font-family:var(--font-display); font-size:92px; line-height:1.1; }
.msg .a { color:var(--accent); }`;
  const js = `
words("#s1-a", 0.4); words("#s1-b", 1.59); out("s1", 3.7); // beat-grid: 1.59
land("#s2-term", 3.7, { y: 60 }); type("s2", ${cmd.length}, 3.9, 1.2); // beat-locked: 3.70s
show("#s2-o0", 5.4); show("#s2-o1", 5.6); show("#s2-o2", 5.8); show("#s2-o3", 5.95); show("#s2-o4", 6.1); // natural timing: lines must hold to be read
out("s2", 8.44);
land("#s3-l", 8.44, { x: -80, y: 0 }); land("#s3-r", 8.56, { x: 80, y: 0 });
// matching lines light up pairwise (accent, not a read): ${CODE.length} rows, 0.13s apart
gsap.utils.toArray("#s3-l .cl").forEach((el, i) => {
  const r = document.querySelectorAll("#s3-r .cl")[i];
  tl.fromTo([el, r], { backgroundColor: "rgba(255,178,36,0)" }, { backgroundColor: "rgba(255,178,36,0.16)", duration: 0.18 }, 9.2 + i * 0.13);
  tl.fromTo([el.querySelector(".tx"), r.querySelector(".tx")], { color: "#9aa1ab" }, { color: "#ece9e1", duration: 0.18 }, 9.2 + i * 0.13);
});
land("#s3-m1", 10.54, { y: 30 }); // beat-locked: 10.54s
// beat-locked: 12.65s. the copy folds into the original, which takes the centre
tl.to("#s3-m1", { opacity: 0, filter: "blur(8px)", duration: 0.18, ease: "power2.in" }, 12.4);
tl.to("#s3-r", { x: -870, opacity: 0, filter: "blur(10px)", duration: 0.5, ease: "power3.in" }, 12.4);
tl.to("#s3-l", { x: 435, duration: 0.6, ease: "power2.inOut" }, 12.65);
land("#s3-m2", 13.0, { y: 30 });
out("s3", 15.28);
land("#s4-b", 15.28, { y: 40 }); land("#s4-s", 15.6, { y: 20 }); out("s4", 18.44);
land("#s5-mark", 18.44, { y: 0, s: 1.12, d: 0.6 }); words("#s5-tag", 18.96); land("#s5-cta", 19.9, { y: 20 });
`;
  const audio = [keys(3.9, 1.2), sfx("click_003.ogg", 5.26, 0.7), hit(8.44, 1), hit(10.54, 2), hit(12.88, 4), hit(15.28, 1), sfx("impactBell_heavy_000.ogg", 18.44, 0.55)].join("\n");
  return { T, html, css, js, audio };
};

// ───────────────────────── video 3: ci gate ─────────────────────────
const ci = () => {
  const T = 21.6, cmd = "samesame -d . -m 6 -q; echo $?";
  const html = [
    scene("s1", 0, 3.27, `<h1 class="hook" id="s1-h">${W("Copy-paste lands")}<br>${W("one")} <span class="w a">pull</span> <span class="w a">request</span> ${W("at a time.")}</h1>`),
    scene("s2", 3.27, 8.74, `<div class="col center" style="gap:40px">${term("s2", cmd, [
      "...",
      `Summary: <b>20 files</b> analyzed, <b>15 duplicate groups</b> (195 duplicated lines)`,
      `<span class="bad">1</span>`,
    ])}<div class="sub" id="s2-s">Exit <b>1</b>: duplicates found.</div></div>`),
    scene("s3", 8.74, 13.11, `<div class="col" style="gap:30px;align-items:center"><div class="kicker" id="s3-k">Exit codes</div>
      <div class="codes">
        <div class="code" id="s3-a"><div class="big" style="color:var(--ok)">0</div><div class="sub">No duplicates found</div></div>
        <div class="code" id="s3-b"><div class="big" style="color:var(--bad)">1</div><div class="sub">Duplicates found</div></div>
        <div class="code" id="s3-c"><div class="big" style="color:var(--accent)">2</div><div class="sub">Error occurred</div></div></div></div>`),
    scene("s4", 13.11, 17.47, `<div class="split">
      <div class="term json" id="s4-j"><div class="bar"><i></i><i></i><i></i></div><div class="body">${esc(`{
  "version": "1.3.1",
  "summary": {
    "files_analyzed": 20,
    "duplicate_groups": 15,
    "total_duplicate_lines": 195
  },
  "duplicates": [ ... ]
}`)}</div></div>
      <div class="flags"><div class="flag" id="s4-f1"><div class="fn">-f json</div><div class="sub">Structured JSON output</div></div>
        <div class="flag" id="s4-f2"><div class="fn">-r &lt;regex&gt;</div><div class="sub">Only matches whose first line matches</div></div></div></div>`),
    scene("s5", 17.47, T, outro("s5", "Fail the build before the copy ships.", "samesame -d . -m 6 -q")),
  ].join("\n");
  const css = `
.codes { display:flex; gap:44px; }
.code { width:500px; padding:44px 40px; background:var(--panel); border:2px solid var(--line); border-radius:18px; display:flex; flex-direction:column; gap:20px; }
.code .big { font-size:200px; }
.split { display:flex; gap:70px; align-items:center; }
.json { width:800px; }
.json .body { font-size:28px; color:var(--ink); white-space:pre; }
.flags { display:flex; flex-direction:column; gap:56px; width:800px; }
.flag { display:flex; flex-direction:column; gap:12px; }
.fn { font-family:var(--font-mono); font-weight:600; font-size:76px; color:var(--accent); }`;
  const js = `
words("#s1-h", 0.3); out("s1", 3.27);
land("#s2-term", 3.27, { y: 60 }); type("s2", ${cmd.length}, 3.5, 1.2);
show("#s2-o0", 5.0); show("#s2-o1", 5.34); show("#s2-o2", 6.0); // beat-grid: 5.34, 6.00
land("#s2-s", 6.3, { y: 20 }); out("s2", 8.74);
// beat-locked: 8.74s; beat-grid (every other beat): 8.74, 9.83, 10.93
land("#s3-k", 8.74, { y: 0 }); land("#s3-a", 8.74, { y: 50 }); land("#s3-b", 9.83, { y: 50 }); land("#s3-c", 10.93, { y: 50 });
out("s3", 13.11);
land("#s4-j", 13.11, { x: -60, y: 0 }); land("#s4-f1", 13.64, { y: 24 }); land("#s4-f2", 14.73, { y: 24 }); // beat-locked: 13.11s
out("s4", 17.47);
land("#s5-mark", 17.47, { y: 0, s: 1.12, d: 0.6 }); words("#s5-tag", 18.02); land("#s5-cta", 19.1, { y: 20 }); // beat-locked: 17.47s
`;
  const audio = [keys(3.5, 1.2), sfx("click_003.ogg", 4.86, 0.7), hit(6.0, 1), hit(8.74, 2), hit(9.83, 4), hit(10.93, 1), hit(13.11, 2), sfx("impactBell_heavy_000.ogg", 17.47, 0.55)].join("\n");
  return { T, html, css, js, audio };
};

for (const [name, make] of Object.entries({ speed, refactor, ci })) {
  sfxN = 0;
  const v = make();
  const rms = JSON.parse(readFileSync(join(HERE, `${name}-audio.json`), "utf8"))
    .frames.slice(0, Math.ceil(v.T * 30) + 2).map((f) => +f.rms.toFixed(2));
  const page = `<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=1920, height=1080" />
    <script src="https://cdn.jsdelivr.net/npm/gsap@3.15.0/dist/gsap.min.js"></script>
    <style>${CSS}${v.css}
    </style>
  </head>
  <body>
    <div id="root" data-composition-id="main" data-start="0" data-duration="${v.T}" data-width="1920" data-height="1080">
      <div id="bg" data-layout-ignore></div>
      <div id="glow" data-layout-ignore></div>
${v.html}
      <audio id="music" class="clip" data-start="0" data-duration="${v.T}" data-track-index="10" data-volume="0.32" data-fade-in="0.3" data-fade-out="1.4" src="assets/music/bed.mp3"></audio>
${v.audio}
    </div>
    <script>
${LIB}
const RMS = ${JSON.stringify(rms)};
${v.js}
glowAt(RMS, ${v.T});
window.__timelines["main"] = tl;
tl.seek(0);
    </script>
  </body>
</html>
`;
  writeFileSync(join(OUT, name, "composition", "index.html"), page);
  console.log(name, v.T + "s");
}
