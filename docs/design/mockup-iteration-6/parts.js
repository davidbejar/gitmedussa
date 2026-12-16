// Shared drawing code of the iteration 6 mockups. Sizes and colours are the product's own; the
// file and line each comes from is written next to it. Everything is in logical points and laid
// on whole points, so a 100 % render stands on whole pixels like the application does.
"use strict";

const T = {
  background: "#16181d", text: "#e6e8ec", muted: "#9aa3b2", toolbar: "#20242b", border: "#2e333c",
  separator: "#262a32", leftPanel: "#1e2128", centre: "#1a1d23", rightPanel: "#262a32",
  chip: "#2c313a", accent: "#35d39a", onAccent: "#0f1420", inputBorder: "#3a404b",
  link: "#8fb3ff", body: "#c3c8d1", onLane: "#11141a", modified: "#ff9a3d", added: "#4cd964",
  deleted: "#ff5d5d", renamed: "#4c8dff", blameOdd: "#1d2026", blameEven: "#1a1d23",
  blameSelected: "#1c2a2b",
};
// theme.rs LANE_PALETTE and AVATAR_PALETTE.
const LANES = ["#2bc4e0", "#4c8dff", "#a56bff", "#f062b5", "#ff5d5d", "#ff9a3d", "#f2c94c", "#4cd964"];
const AVATARS = ["#4f46a8", "#36639f", "#a63d5f", "#2b7566", "#995317", "#7a4a9e", "#2f7a8c", "#8a3f3f", "#5f7a2e", "#6b5b95"];

function rgba(hex, a) {
  const n = parseInt(hex.slice(1), 16);
  return `rgba(${n >> 16},${(n >> 8) & 255},${n & 255},${a})`;
}
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;");

// ---------------------------------------------------------------- the invented repository
const PEOPLE = {
  MO: { name: "Mira Okafor", av: 3 }, LB: { name: "Lena Brandt", av: 2 }, KW: { name: "Kenji Watanabe", av: 4 },
  AR: { name: "Ana Ruiz", av: 5 }, TL: { name: "Teo Lindqvist", av: 1 }, SP: { name: "Sam Patel", av: 6 },
  JD: { name: "Jonas Dahl", av: 7 }, NB: { name: "Noor Bakir", av: 8 },
};
// Newest first. labels: [name, kind] with kind branch | remote | tag | head (checked out).
const COMMITS = [
  { id: "a1", p: ["a3"], who: "MO", co: ["Claude Opus 5.5", "Teo Lindqvist"], s: "Draw the crossed eye for hidden branches", d: "12 minutes ago", sha: "4be91c0", labels: [["feature/hide-solo", "branch"], ["origin/feature/hide-solo", "remote"]] },
  { id: "a2", p: ["a5"], who: "LB", s: "Explain hiding and soloing in the guide", d: "1 hour ago", sha: "c03d7a2", labels: [["docs/user-guide", "branch"]] },
  { id: "a3", p: ["a6"], who: "MO", co: ["Claude Sonnet 5"], s: "Keep hidden branches across restarts", d: "2 hours ago", sha: "9e1f4b8" },
  { id: "s1", p: ["a7"], stash: true, s: "On fix/tab-order: tab drag ghost", d: "3 hours ago", sha: "77ab01d", who: "KW" },
  { id: "a4", p: ["a7"], who: "KW", s: "Stop the tab ghost from flickering", d: "3 hours ago", sha: "e5c2290", labels: [["fix/tab-order", "branch"], ["origin/fix/tab-order", "remote"], ["tab-ghost-spike", "branch"]] },
  { id: "a5", p: ["a6", "a9"], who: "AR", s: "Merge pull request #212 from feature/blame-gutter", d: "5 hours ago", sha: "0d4e8f1", labels: [["main", "head"], ["origin/main", "remote"], ["v0.6.0-rc1", "tag"]] },
  { id: "a6", p: ["a10"], who: "AR", co: ["Claude Opus 5.5", "Lena Brandt"], s: "Read co-authors when the pointer rests", d: "6 hours ago", sha: "3f77c1e" },
  { id: "a7", p: ["a8"], who: "KW", s: "Name the tab under the pointer", d: "yesterday", sha: "b819d03" },
  { id: "a9", p: ["a11"], who: "TL", s: "Let the blame gutter grow to 400", d: "yesterday", sha: "61c0aa4", labels: [["feature/blame-gutter", "branch"]] },
  { id: "a8", p: ["a10"], who: "KW", s: "Order tabs by last use", d: "yesterday", sha: "fa30b57" },
  { id: "a10", p: ["a12"], who: "SP", s: "Measure the graph at 100,000 commits", d: "2 days ago", sha: "2c9de6f" },
  { id: "a11", p: ["a12"], who: "TL", s: "Draw the gutter's resting line", d: "2 days ago", sha: "8d1b7e2" },
  { id: "a12", p: ["a13", "a14"], who: "LB", s: "Merge branch 'release/0.5'", d: "3 days ago", sha: "47aa0c9", labels: [["v0.5.1", "tag"]] },
  { id: "a13", p: ["a15"], who: "LB", s: "Tidy the changelog", d: "3 days ago", sha: "5e6f210" },
  { id: "a14", p: ["a15"], who: "AR", s: "Fix the divider's double-click reset", d: "4 days ago", sha: "d2c48b1", labels: [["release/0.5", "branch"], ["origin/release/0.5", "remote"]] },
  { id: "a15", p: ["a16"], who: "MO", s: "Save the panel sizes once for all tabs", d: "5 days ago", sha: "19b3f5e" },
  { id: "a16", p: ["a17"], who: "SP", s: "Shrink panels in a narrow window", d: "5 days ago", sha: "aa07d34" },
  { id: "a17", p: ["a18"], who: "JD", s: "Collapse the left panel to a strip", d: "6 days ago", sha: "6f2e8c1" },
  { id: "a18", p: ["a19"], who: "NB", s: "Add the shared divider", d: "1 week ago", sha: "c4d90b7" },
  { id: "a19", p: ["a20"], who: "TL", s: "Give the history list a draggable edge", d: "1 week ago", sha: "0b8e3a5" },
  { id: "a20", p: ["a21"], who: "MO", s: "Draw the stash head as an outline", d: "1 week ago", sha: "93fd1c2" },
  { id: "a21", p: [], who: "SP", s: "Start the 0.5.1 fix round", d: "2 weeks ago", sha: "e71a6d0" },
];
// A second history for sheet 2d: five stashes among the ordinary lanes (stash@{0} at the top).
const COMMITS2 = [
  { id: "b1", p: ["b4"], who: "MO", s: "Draw the crossed eye for hidden branches", d: "12 minutes ago", sha: "4be91c0", labels: [["feature/hide-solo", "branch"]] },
  { id: "t1", p: ["b4"], stash: true, s: "On feature/hide-solo: menu icons", d: "20 minutes ago", sha: "a71c3e0", who: "MO" },
  { id: "b2", p: ["b5"], who: "LB", s: "Explain hiding and soloing in the guide", d: "1 hour ago", sha: "c03d7a2", labels: [["docs/user-guide", "branch"]] },
  { id: "b3", p: ["b6"], who: "KW", s: "Stop the tab ghost from flickering", d: "2 hours ago", sha: "e5c2290", labels: [["fix/tab-order", "branch"]] },
  { id: "b4", p: ["b7"], who: "MO", s: "Keep hidden branches across restarts", d: "2 hours ago", sha: "9e1f4b8" },
  { id: "t2", p: ["b6"], stash: true, s: "On fix/tab-order: tab drag ghost", d: "3 hours ago", sha: "77ab01d", who: "KW" },
  { id: "b5", p: ["b7", "b8"], who: "AR", s: "Merge pull request #212 from feature/blame-gutter", d: "5 hours ago", sha: "0d4e8f1", labels: [["main", "head"], ["origin/main", "remote"]] },
  { id: "b6", p: ["b9"], who: "KW", s: "Name the tab under the pointer", d: "yesterday", sha: "b819d03" },
  { id: "t3", p: ["b8"], stash: true, s: "On feature/blame-gutter: wider gutter", d: "yesterday", sha: "5d02b9e", who: "TL" },
  { id: "b8", p: ["b10"], who: "TL", s: "Let the blame gutter grow to 400", d: "yesterday", sha: "61c0aa4", labels: [["feature/blame-gutter", "branch"]] },
  { id: "t5", p: ["b11"], stash: true, s: "WIP on main: co-author tooltip", d: "2 days ago", sha: "e40b6a3", who: "AR" },
  { id: "b7", p: ["b10"], who: "AR", s: "Read co-authors when the pointer rests", d: "yesterday", sha: "3f77c1e" },
  { id: "b9", p: ["b10"], who: "KW", s: "Order tabs by last use", d: "2 days ago", sha: "fa30b57" },
  { id: "t4", p: ["b10"], stash: true, s: "WIP on main: benchmark notes", d: "2 days ago", sha: "c8e14f2", who: "SP" },
  { id: "b10", p: ["b11"], who: "SP", s: "Measure the graph at 100,000 commits", d: "2 days ago", sha: "2c9de6f" },
  { id: "b11", p: ["b12"], who: "LB", s: "Tidy the changelog", d: "3 days ago", sha: "5e6f210" },
  { id: "b12", p: [], who: "MO", s: "Save the panel sizes once for all tabs", d: "3 days ago", sha: "19b3f5e" },
];
const initials = (who) => who;

// ---------------------------------------------------------------- geometry (graph/geometry.rs)
const G = { ROW_H: 34, LANE_W: 30, PAD: 6, LINE_W: 2, NODE: 26, DOT: 10, DOT_RING: 2.5, ELBOW: 8 };
const laneX = (i) => G.PAD + i * G.LANE_W + G.LANE_W / 2; // the middle of lane i's line

// A plain lane assignment for the sample history: one lane per open line, the first parent stays
// in the node's lane, a merge's other parent opens a lane to the right.
function layout(commits) {
  const lanes = [];
  let colour = 0;
  const rows = [];
  for (const c of commits) {
    const before = lanes.map((l) => (l ? { ...l } : null));
    let idx = [];
    lanes.forEach((l, i) => { if (l && l.id === c.id) idx.push(i); });
    let node;
    if (!idx.length) {
      node = lanes.indexOf(null);
      if (node < 0) node = lanes.length;
      lanes[node] = { id: c.id, c: colour++ % 8 };
    } else node = idx[0];
    const col = lanes[node].c;
    const into = idx.slice(1).map((j) => ({ from: j, c: lanes[j].c }));
    for (const j of idx.slice(1)) lanes[j] = null;
    lanes[node] = c.p.length ? { id: c.p[0], c: col } : null;
    const outs = [];
    for (const p of c.p.slice(1)) {
      let k = lanes.findIndex((l) => l && l.id === p);
      if (k < 0) {
        k = lanes.findIndex((l, i) => !l && i !== node);
        if (k < 0) k = lanes.length;
        lanes[k] = { id: p, c: colour++ % 8 };
      }
      outs.push({ to: k, c: lanes[k].c });
    }
    while (lanes.length && !lanes[lanes.length - 1]) lanes.pop();
    const after = lanes.map((l) => (l ? { ...l } : null));
    rows.push({ c, node, col, before, after, into, outs, merge: c.p.length > 1 });
  }
  const width = Math.max(...rows.map((r) => Math.max(r.before.length, r.after.length, r.node + 1)));
  return { rows, lanes: width };
}

// The SVG of the lines of one row, `w` wide.
function rowLines(r, w, labelled, downFrom) {
  const mid = G.ROW_H / 2, E = G.ELBOW, H = G.ROW_H;
  let s = "";
  const line = (x, y0, y1, c) => { s += `<rect x="${x - 1}" y="${y0}" width="2" height="${y1 - y0}" fill="${LANES[c]}"/>`; };
  r.before.forEach((l, i) => {
    if (!l || i === r.node || r.into.some((t) => t.from === i)) return;
    const a = r.after[i];
    if (a && a.id === l.id) line(laneX(i), 0, H, l.c);
    else line(laneX(i), 0, mid, l.c);
  });
  r.after.forEach((l, i) => {
    if (!l || i === r.node) return;
    const b = r.before[i];
    if (b && b.id === l.id && !r.into.some((t) => t.from === i)) return;
    if (r.outs.some((o) => o.to === i)) return;
    line(laneX(i), mid, H, l.c);
  });
  if (r.before[r.node] && r.before[r.node].id === r.c.id) line(laneX(r.node), 0, mid, r.col);
  if (r.after[r.node]) line(laneX(r.node), downFrom ?? mid, H, r.col);
  const nx = laneX(r.node);
  for (const t of r.into) {
    const x = laneX(t.from), dir = x > nx ? -1 : 1;
    s += `<path d="M${x} 0 V${mid - E} Q${x} ${mid} ${x + dir * E} ${mid} H${nx}" fill="none" stroke="${LANES[t.c]}" stroke-width="2"/>`;
  }
  for (const o of r.outs) {
    const x = laneX(o.to), dir = x > nx ? 1 : -1;
    s += `<path d="M${nx} ${mid} H${x - dir * E} Q${x} ${mid} ${x} ${mid + E} V${H}" fill="none" stroke="${LANES[o.c]}" stroke-width="2"/>`;
    const b = r.before[o.to];
    if (b && r.after[o.to] && b.id === r.after[o.to].id) line(x, 0, H, b.c);
  }
  if (labelled) s += `<rect x="0" y="${mid - 1}" width="${nx}" height="2" fill="${LANES[r.col]}"/>`;
  return s;
}

// ---------------------------------------------------------------- the D2 stash head (graph/stash_head.rs)
const RIGHT = [[[5.16, 0], [5.76, 5.4]], [[6, 9.6], [4.68, 11.4]], [[4.32, 12], [3.6, 12]]];
const HEAD_H = 12;
function shieldCurves(k) {
  const [[c1, p1], [c2, p2], [c3, p3]] = RIGHT;
  const q = (side, c, t) => ({ ctrl: [side * c[0] * k, c[1] * k], to: [side * t[0] * k, t[1] * k] });
  return [q(1, c1, p1), q(1, c2, p2), q(1, c3, p3), { ctrl: [0, HEAD_H * k], to: [-p3[0] * k, p3[1] * k] },
    q(-1, c3, p2), q(-1, c2, p1), q(-1, c1, [0, 0])];
}
function flatten(curves, steps) {
  const pts = [[0, 0]];
  let from = [0, 0];
  for (const q of curves) {
    for (let i = 1; i <= steps; i++) {
      const t = i / steps, u = 1 - t;
      pts.push([u * u * from[0] + 2 * u * t * q.ctrl[0] + t * t * q.to[0], u * u * from[1] + 2 * u * t * q.ctrl[1] + t * t * q.to[1]]);
    }
    from = q.to;
  }
  pts[pts.length - 1] = [0, 0];
  return pts;
}
function cumul(p) { const o = [0]; let s = 0; for (let i = 1; i < p.length; i++) { s += Math.hypot(p[i][0] - p[i - 1][0], p[i][1] - p[i - 1][1]); o.push(s); } return o; }
function pointAt(p, c, at) {
  let j = 0; while (j < c.length - 2 && c[j + 1] <= at) j++;
  const span = c[j + 1] - c[j], t = span > 0 ? (at - c[j]) / span : 0;
  return [p[j][0] + (p[j + 1][0] - p[j][0]) * t, p[j][1] + (p[j + 1][1] - p[j][1]) * t];
}
function slice(p, c, a, b) { const o = [pointAt(p, c, a)]; p.forEach((q, i) => { if (c[i] > a && c[i] < b) o.push(q); }); o.push(pointAt(p, c, b)); return o; }

// A stash head. opts: h (head height, 12 = D2), stroke, dashes, gap, eyes, tongue, scale (1 or 2
// for pixel snapping, as the product snaps). Returns SVG for a head whose axis is x = 0 and whose
// outer bottom is `bottom`.
function stashHead(o) {
  const h = o.h ?? 12, f = h / 12, scale = o.scale ?? 1;
  const snap = (v) => Math.max(1, Math.round(v * scale)) / scale;
  const sw = snap(o.stroke ?? 2), bottom = o.bottom, top = bottom - h;
  const k = (h - sw) / 12; // the centre line: the head's curves made smaller so the stroke fills h
  const path = flatten(shieldCurves(k), 6), cum = cumul(path), len = cum[cum.length - 1];
  const cheekY = 7 * k;
  let j = path.findIndex((p) => p[1] >= cheekY); if (j < 1) j = 1;
  const t = (cheekY - path[j - 1][1]) / (path[j][1] - path[j - 1][1]);
  const cheek = cum[j - 1] + (cum[j] - cum[j - 1]) * t;
  const n = o.dashes ?? 3, gap = (o.gap ?? 2) * (o.gapScale ?? 1);
  const jaw = len - 2 * cheek, dash = (jaw - (n - 1) * gap) / n;
  const lt = top + sw / 2, P = (pts) => pts.map((q) => `${q[0].toFixed(3)},${(lt + q[1]).toFixed(3)}`).join(" ");
  const c = o.colour, bg = o.fill ?? T.centre;
  let s = `<polygon points="${P(path.slice(0, -1))}" fill="${bg}"/>`;
  if (o.solid) s += `<polygon points="${P(path.slice(0, -1))}" fill="none" stroke="${c}" stroke-width="${sw}"/>`;
  else {
    // jawCentre: where along the outline the middle of the dashed jaw is, as a share of its
    // length from the top (0.5 = the chin, as built; 0.25 = the right side).
    const off = ((o.jawCentre ?? 0.5) - 0.5) * len;
    const path2 = path.concat(path.slice(1)), cum2 = cum.concat(cum.slice(1).map((x) => x + len));
    const piece = (a, b) => { const a2 = (((a + off) % len) + len) % len; return slice(path2, cum2, a2, a2 + (b - a)); };
    const crown = piece(len - cheek, len + cheek);
    s += `<polyline points="${P(crown)}" fill="none" stroke="${c}" stroke-width="${sw}" stroke-linejoin="round"/>`;
    for (let i = 0; i < n; i++) {
      const a = cheek + i * (dash + gap), b = i === n - 1 ? len - cheek : a + dash;
      s += `<polyline points="${P(piece(a, b))}" fill="none" stroke="${c}" stroke-width="${sw}" stroke-linejoin="round"/>`;
    }
  }
  if (o.tongue !== false) {
    const tw = snap(1.04 * (o.tongueScale ?? 1)), lanePx = Math.max(1, Math.round(2 * scale)), tPx = Math.max(1, Math.round(1.04 * (o.tongueScale ?? 1) * scale));
    const sh = lanePx % 2 === tPx % 2 ? 0 : 0.5 / scale, ts = o.tongueScale ?? f;
    const st = [top + 0.3 * ts, top - 1.91 * ts], pr = [1.09 * ts, top - 3.27 * ts];
    s += `<polyline points="${sh},${st[0]} ${sh},${st[1]}" stroke="${c}" stroke-width="${tw}" fill="none"/>`;
    s += `<polyline points="${sh - pr[0]},${pr[1]} ${sh},${st[1]} ${sh + pr[0]},${pr[1]}" stroke="${c}" stroke-width="${tw}" fill="none" stroke-linejoin="round" stroke-linecap="round"/>`;
  }
  if (o.eyes !== false) {
    const e = o.eye ?? [2.1 * f, 6.3 * f, 1.0 * f];
    s += `<circle cx="${-e[0]}" cy="${top + e[1]}" r="${e[2]}" fill="${c}"/><circle cx="${e[0]}" cy="${top + e[1]}" r="${e[2]}" fill="${c}"/>`;
  }
  if (o.rotate) s = `<g transform="rotate(${o.rotate} 0 ${top + h / 2})">${s}</g>`;
  return s;
}

// A stash head turned by `rotate` degrees (clockwise) about its middle, and where a 2 pt lane
// line on its axis must stop above it and may start below it so that it touches the outline
// and nothing else (the tongue included).
function turnedHead(o) {
  const h = o.h ?? 12, bottom = o.bottom, top = bottom - h, cy = top + h / 2, sw = 2;
  const k = (h - sw) / 12, path = flatten(shieldCurves(k), 24);
  const th = ((o.rotate || 0) * Math.PI) / 180, cs = Math.cos(th), sn = Math.sin(th);
  const rot = ([x, y]) => [x * cs - (y - cy) * sn, cy + x * sn + (y - cy) * cs];
  const outline = path.map(([x, y]) => rot([x, top + sw / 2 + y]));
  const ts = o.tongueScale ?? 1;
  const tongue = o.tongue === false ? [] : [[0, top + 0.3 * ts], [0, top - 1.91 * ts], [-1.09 * ts, top - 3.27 * ts], [1.09 * ts, top - 3.27 * ts]].map(rot);
  // Sample the outline's edges densely and keep what lies over the line (|x| <= 1 + 0.5).
  const near = [];
  const add = (a, b, pad) => { for (let t = 0; t <= 1; t += 0.05) { const x = a[0] + (b[0] - a[0]) * t, y = a[1] + (b[1] - a[1]) * t; if (Math.abs(x) <= 1.5 + pad) near.push([y, pad]); } };
  for (let i = 1; i < outline.length; i++) add(outline[i - 1], outline[i], sw / 2);
  if (tongue.length) { add(tongue[0], tongue[1], 0.6); add(tongue[1], tongue[2], 0.6); add(tongue[1], tongue[3], 0.6); }
  const ys = near.map(([y, pad]) => [y - pad, y + pad]);
  const upEnd = Math.floor(Math.min(...ys.map((v) => v[0]), cy));
  const downStart = Math.ceil(Math.max(...ys.map((v) => v[1]), cy));
  const all = outline.concat(tongue);
  const bounds = { minX: Math.min(...all.map((q) => q[0])) - sw / 2, maxX: Math.max(...all.map((q) => q[0])) + sw / 2, minY: Math.min(...all.map((q) => q[1])) - sw / 2, maxY: Math.max(...all.map((q) => q[1])) + sw / 2 };
  return { svg: stashHead(o), upEnd, downStart, bounds };
}

// A stash as a tiny snake: a short body that leaves a lane line (whose middle is x = 0) and ends
// in the D2 head turned `rotate` degrees, its middle at (hx, hy). body: "arc" leaves the line
// sideways and bends up into the head's axis; "s" leaves along the line, then bends out and back;
// "stub" is straight, with a bend at the chin; "flat" runs level on whole pixels, then turns into the chin. dashed: the body in 2 on, 1.5 off.
function tinyStash(o) {
  const th = ((o.rotate || 0) * Math.PI) / 180, sn = Math.sin(th), cs = Math.cos(th);
  const H = [o.hx, o.hy], u = [sn, -cs];
  const chin = [H[0] - 6 * sn, H[1] + 6 * cs];
  const into = [chin[0] - u[0] * 1, chin[1] - u[1] * 1]; // one point inside, under the fill
  let P0, c1, c2;
  if (o.body === "s") { P0 = [0, chin[1] + (o.drop ?? 9)]; c1 = [0, P0[1] - 5]; c2 = [chin[0] - u[0] * 5, chin[1] - u[1] * 5]; }
  else if (o.body === "flat") { P0 = [0, Math.round(chin[1])]; c1 = [chin[0] * 0.75, P0[1]]; c2 = c1; }
  else if (o.body === "stub") { P0 = [0, chin[1] + (o.drop ?? 3)]; c1 = P0; c2 = chin; }
  else { P0 = [0, chin[1] + (o.drop ?? 3)]; c1 = [chin[0] * 0.55, P0[1]]; c2 = [chin[0] - u[0] * 2.5, chin[1] - u[1] * 2.5]; }
  const bez = (t) => { const v = 1 - t; return [0, 1].map((k) => v * v * v * P0[k] + 3 * v * v * t * c1[k] + 3 * v * t * t * c2[k] + t * t * t * chin[k]); };
  // The visible length: from where the body leaves the 2 pt line (x = 1) to the chin.
  let len = 0, prev = bez(0);
  for (let i = 1; i <= 200; i++) { const q = bez(i / 200); if (Math.abs(q[0]) > 1 || Math.abs(prev[0]) > 1) len += Math.hypot(q[0] - prev[0], q[1] - prev[1]); prev = q; }
  const head = turnedHead({ h: 12, bottom: o.hy + 6, rotate: o.rotate, colour: o.colour, scale: o.scale ?? 1, tongueScale: o.tongueScale });
  const d = `M${P0[0]} ${P0[1]} C${c1[0]} ${c1[1]} ${c2[0]} ${c2[1]} ${chin[0]} ${chin[1]} L${into[0]} ${into[1]}`;
  const body = `<path d="${d}" fill="none" stroke="${o.colour}" stroke-width="2" ${o.dashed ? 'stroke-dasharray="2 1.5"' : ""}/>`;
  return { svg: body + `<g transform="translate(${o.hx},0)">${head.svg}</g>`, bodyLen: len, from: P0[1], clearLeft: o.hx + head.bounds.minX - 1, right: o.hx + head.bounds.maxX, top: head.bounds.minY };
}

// ---------------------------------------------------------------- small elements
function disc(who, size, font) {
  const p = PEOPLE[who];
  return `<div style="width:${size}px;height:${size}px;border-radius:50%;background:${AVATARS[p.av]};color:#fff;font-size:${font}px;font-weight:700;line-height:${font + 1}px;display:flex;align-items:center;justify-content:center;flex:none">${who}</div>`;
}
// The avatar node of the graph (graph/view.rs ~1640): 26 pt, 2 pt ring, 1.5 pt padding.
function avatarNode(who, colour, x, y, size = 26, font = 9.5) {
  return `<div class="abs" style="left:${x}px;top:${y}px;width:${size}px;height:${size}px;border-radius:50%;border:2px solid ${colour};background:${T.centre};padding:1.5px;display:flex">${disc(who, size - 7, font)}</div>`;
}
// A label chip (graph/view.rs label_chip): 20 high, radius 5, 1 pt border, 11.5 pt.
function chip(name, kind, lane, width) {
  const filled = kind === "head", tag = kind === "tag";
  const bg = filled ? lane : tag ? T.chip : rgba(lane, 0.16);
  const bd = filled ? lane : tag ? T.border : rgba(lane, 0.55);
  const fg = filled ? T.onLane : T.text;
  const w = width ? `width:${width}px;` : "";
  return `<div class="trunc" style="${w}flex:none;height:20px;padding:0 6px;display:flex;align-items:center;border-radius:5px;border:1px solid ${bd};background:${bg};color:${fg};font-size:11.5px;font-weight:${filled ? 700 : 500}"><span class="trunc">${esc(name)}</span></div>`;
}
function moreChip(n) {
  return `<div style="flex:none;width:30px;height:20px;border-radius:5px;background:${T.chip};color:${T.muted};font-size:11px;display:flex;align-items:center;justify-content:center">+${n}</div>`;
}
const CHAR_W = 6.4, CHIP_CHROME = 18, CHIP_MAX = 168; // graph/columns.rs
const chipW = (name) => Math.min(CHIP_MAX, Math.round(name.length * CHAR_W + CHIP_CHROME));

// Stroked icons on the 24 grid (shell/left_panel/icons.rs draws its icons the same way).
const ICON = {
  branch: '<circle cx="6" cy="5" r="2.2"/><circle cx="6" cy="19" r="2.2"/><circle cx="18" cy="7" r="2.2"/><path d="M6 7.2V16.8M18 9.2C18 14.2 12 13.6 6.8 17.4"/>',
  folder: '<path d="M3.5 7Q3.5 5.5 5 5.5H9.2L11.2 7.5H19Q20.5 7.5 20.5 9V17.5Q20.5 19 19 19H5Q3.5 19 3.5 17.5Z"/>',
  // The "window with a side bar" glyphs of the collapse controls (shell/left_panel/icons.rs
  // SIDEBAR_LEFT and SIDEBAR_RIGHT, drawn 16 pt with a 1.8 line by shell/panel_strip.rs control).
  sidebarLeft: '<path d="M5.5 4.5L18.5 4.5Q21 4.5 21 7L21 17Q21 19.5 18.5 19.5L5.5 19.5Q3 19.5 3 17L3 7Q3 4.5 5.5 4.5Z M8.5 4.5L8.5 19.5"/>',
  sidebarRight: '<path d="M18.5 4.5L5.5 4.5Q3 4.5 3 7L3 17Q3 19.5 5.5 19.5L18.5 19.5Q21 19.5 21 17L21 7Q21 4.5 18.5 4.5Z M15.5 4.5L15.5 19.5"/>',
  chevDown: '<path d="M6 9L12 15L18 9"/>', chevRight: '<path d="M9 6L15 12L9 18"/>', chevLeft: '<path d="M15 6L9 12L15 18"/>',
  local: '<path d="M5 15V6.5Q5 5 6.5 5H17.5Q19 5 19 6.5V15Z M2.5 18.5H21.5"/>',
  cloud: '<path d="M7.5 18.5H17C19.5 18.5 21.5 16.8 21.5 14.5C21.5 12.4 19.8 10.7 17.6 10.55C17.2 7.9 14.8 6 12 6C9 6 6.6 8.3 6.1 11.4C4 11.6 2.4 13.2 2.4 15C2.4 17 4.5 18.5 7.5 18.5Z"/>',
  tag: '<path d="M3.5 12V4.5Q3.5 3.5 4.5 3.5H12L20.5 12L12 20.5Z"/><circle cx="8" cy="8" r="1.3"/>',
  stash: '<path d="M3.5 4.5H20.5V8.5H3.5Z M5 8.5V19Q5 20 6 20H18Q19 20 19 19V8.5 M10 12.5H14"/>',
  tick: '<path d="M5 12.5L9.5 17L19 7"/>', up: '<path d="M12 19V5M6.5 10.5L12 5L17.5 10.5"/>', down: '<path d="M12 5V19M6.5 13.5L12 19L17.5 13.5"/>',
  filter: '<path d="M4 6H20M7 12H17M10 18H14"/>', search: '<circle cx="11" cy="11" r="6.5"/><path d="M16 16L20 20"/>',
  history: '<path d="M4 12A8 8 0 1 0 6.5 6.2M4 4V8H8M12 8V12L15 14"/>', close: '<path d="M6 6L18 18M18 6L6 18"/>',
};
function icon(name, size, stroke, colour, extra = "") {
  return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" style="flex:none;${extra}" fill="none" stroke="${colour}" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round">${ICON[name] || name}</svg>`;
}

// ---------------------------------------------------------------- hide and solo glyphs, three styles
// Our own drawings on the 24 grid. Style A: stroked like the left panel's icons. B: the hidden
// state as a closed eye, solo as a viewfinder. C: solid shapes.
const EYE_OUTLINE = "M2.5 12C4.6 7.6 8 5.5 12 5.5C16 5.5 19.4 7.6 21.5 12C19.4 16.4 16 18.5 12 18.5C8 18.5 4.6 16.4 2.5 12Z";
const GLYPH = {
  A: {
    eye: `<path d="${EYE_OUTLINE}"/><circle cx="12" cy="12" r="3"/>`,
    hidden: `<path d="${EYE_OUTLINE}"/><circle cx="12" cy="12" r="3"/><path d="M4 4L20 20" stroke="var(--cut)" stroke-width="5"/><path d="M4 4L20 20"/>`,
    solo: `<circle cx="12" cy="12" r="8.5"/><circle cx="12" cy="12" r="3.2" fill="currentColor" stroke="none"/>`,
  },
  B: {
    eye: `<path d="${EYE_OUTLINE}"/><circle cx="12" cy="12" r="3"/>`,
    hidden: `<path d="M2.5 10.5C4.6 14.6 8 16.5 12 16.5C16 16.5 19.4 14.6 21.5 10.5M5.6 14.2L3.6 16.6M9.4 16.1L8.6 19.2M14.6 16.1L15.4 19.2M18.4 14.2L20.4 16.6"/>`,
    solo: `<path d="M3.5 8V3.5H8M16 3.5H20.5V8M20.5 16V20.5H16M8 20.5H3.5V16"/><circle cx="12" cy="12" r="3.6" fill="currentColor" stroke="none"/>`,
  },
  C: {
    eye: `<path d="${EYE_OUTLINE}" fill="currentColor"/><circle cx="12" cy="12" r="3.4" fill="var(--cut)" stroke="none"/>`,
    hidden: `<path d="${EYE_OUTLINE}" fill="currentColor" opacity="0.55"/><circle cx="12" cy="12" r="3.4" fill="var(--cut)" stroke="none"/><path d="M4 4L20 20" stroke="var(--cut)" stroke-width="5.5"/><path d="M4 4L20 20" stroke-width="2.2"/>`,
    solo: `<circle cx="12" cy="12" r="9.5" fill="currentColor" stroke="none"/><circle cx="12" cy="12" r="5.2" fill="var(--cut)" stroke="none"/><circle cx="12" cy="12" r="2.6" fill="currentColor" stroke="none"/>`,
  },
};
// `cut` is the colour behind the glyph (the slash's gap and the cut-outs).
function glyph(style, which, size, colour, cut, stroke = 1.8) {
  return `<svg width="${size}" height="${size}" viewBox="0 0 24 24" style="flex:none;color:${colour};--cut:${cut}" fill="none" stroke="currentColor" stroke-width="${stroke}" stroke-linecap="round" stroke-linejoin="round">${GLYPH[style][which]}</svg>`;
}

// ---------------------------------------------------------------- window chrome
// The Mac's own title bar (the product draws none on the Mac), 28 pt.
function titleBar(w) {
  const dot = (x, c) => `<div class="abs" style="left:${x}px;top:8px;width:12px;height:12px;border-radius:50%;background:${c}"></div>`;
  return `<div class="abs" style="left:0;top:0;width:${w}px;height:28px;background:#2a2b2f;border-bottom:1px solid #111">${dot(12, "#ff5f57")}${dot(32, "#febc2e")}${dot(52, "#28c840")}<div class="abs" style="left:78px;top:6px;font-size:13px;font-weight:600;color:#c9ccd2">gitMedussa</div></div>`;
}
// The tab bar (shell/tab_bar.rs): 40 high, 8 pt sides, tabs 34 high at the bottom with an 8 pt
// top radius; the title 13 pt semibold from 14 pt in, the close box 22 pt with 8 pt each side; the
// "+" box 28 pt, 4 pt after the tabs and 3 pt above the bottom.
function tabBar(w, top) {
  const tabW = Math.max(100, Math.min(240, 14 + 72 + 4 + 22 + 16));
  return `<div class="abs" style="left:0;top:${top}px;width:${w}px;height:40px;background:${T.background}">
    <div class="abs" style="left:8px;top:6px;height:34px;width:${tabW}px;background:${T.toolbar};border-top:1px solid ${T.border};border-radius:8px 8px 0 0;display:flex;align-items:center">
      <div style="flex:1;padding-left:14px;padding-right:4px;font-size:13px;font-weight:600;white-space:nowrap">demo-repo</div>
      <div style="width:22px;height:22px;margin:0 8px;border-radius:6px;color:${T.muted};display:flex;align-items:center;justify-content:center;font-size:14px">×</div></div>
    <div class="abs" style="left:${8 + tabW + 2 + 4}px;top:9px;width:28px;height:28px;border-radius:7px;color:${T.muted};font-size:16px;display:flex;align-items:center;justify-content:center">+</div></div>`;
}
// The toolbar (shell/toolbar.rs): 60 high, 12 pt sides, three groups 12 pt apart. Left: the
// branch switcher, dimmed. Middle: the tool buttons (54 x 46, glyph 17, label 11, all dimmed),
// 4 pt apart, with a 1 x 26 rule (6 pt each side) after Redo and after Push. Right: Refresh, the
// search box (240 x 32) and the "…" button (36 x 36), 8 pt apart.
function toolbar(w, top) {
  const D = 0.42;
  const btn = (x, g, l, on) => `<div class="abs" style="left:${x}px;top:7px;width:54px;height:46px;border-radius:8px;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:3px;opacity:${on ? 1 : D}"><div style="font-size:17px;line-height:18px">${g}</div><div style="font-size:11px">${l}</div></div>`;
  const mid = 7 * 54 + 8 * 4 + 2 * 13, side = (w - 24 - 24 - mid) / 2;
  let x = Math.round(12 + side + 12);
  let m = "";
  for (const it of [["←", "Undo"], ["→", "Redo"], "|", ["↓", "Pull"], ["↑", "Push"], "|", ["+", "Branch"], ["‹", "Stash"], ["›", "Pop"]]) {
    if (it === "|") { m += `<div class="abs" style="left:${x + 6}px;top:17px;width:1px;height:26px;background:${T.border}"></div>`; x += 13 + 4; continue; }
    m += btn(x, it[0], it[1]); x += 54 + 4;
  }
  const more = w - 12 - 36, search = more - 8 - 240, refresh = search - 8 - 54;
  return `<div class="abs" style="left:0;top:${top}px;width:${w}px;height:60px;background:${T.toolbar};border-bottom:1px solid ${T.border}">
    <div class="abs" style="left:12px;top:8px;height:44px;padding:0 10px;display:flex;align-items:center;gap:10px;opacity:${D}">
      <div style="width:28px;height:28px;border-radius:7px;background:${T.chip};color:${T.accent};display:flex;align-items:center;justify-content:center;font-size:15px">+</div>
      <div><div style="font-size:11px;color:${T.muted}">demo-repo</div><div style="font-size:13px;font-weight:600">main</div></div></div>
    ${m}${btn(refresh, "↻", "Refresh", true)}
    <div class="abs" style="left:${search}px;top:14px;width:240px;height:32px;border-radius:8px;border:1px solid ${T.border};background:${T.background};display:flex;align-items:center;gap:8px;padding:0 10px;color:${T.muted};font-size:12.5px">${icon("search", 14, 2, T.muted)}Search commits</div>
    <div class="abs" style="left:${more}px;top:12px;width:36px;height:36px;border-radius:8px;opacity:${D};display:flex;align-items:center;justify-content:center;font-size:16px">…</div></div>`;
}
// The status bar (shell/status_bar.rs): 26 high, 11.5 pt, muted, gap 16.
function statusBar(w, top, extra = "") {
  return `<div class="abs" style="left:0;top:${top}px;width:${w}px;height:26px;background:${T.background};border-top:1px solid ${T.border};display:flex;align-items:center;gap:16px;padding:0 12px;font-size:11.5px;color:${T.muted}">
    <div>demo-repo</div><div style="opacity:.6">main</div><div>2,184 commits loaded</div>${extra}<div style="flex:1"></div><div style="opacity:.6">100%</div></div>`;
}

// ---------------------------------------------------------------- the left panel (shell/left_panel)
// Rows: [kind, depth, label, extra] — kind section | folder | branch | tag | stash.
const PANEL_ROWS = [
  ["section", 0, "LOCAL", { count: 7, icon: "local" }],
  ["branch", 1, "main", { checked: true }],
  ["folder", 1, "docs"],
  ["branch", 2, "user-guide", { ahead: 2, full: "docs/user-guide" }],
  ["folder", 1, "feature"],
  ["branch", 2, "blame-gutter", { full: "feature/blame-gutter" }],
  ["branch", 2, "hide-solo", { ahead: 1, behind: 3, full: "feature/hide-solo" }],
  ["folder", 1, "fix"],
  ["branch", 2, "tab-order", { full: "fix/tab-order" }],
  ["branch", 1, "release/0.5", {}],
  ["branch", 1, "tab-ghost-spike", {}],
  ["section", 0, "REMOTE", { count: 4, icon: "cloud" }],
  ["folder", 1, "origin", { cloud: true }],
  ["branch", 2, "feature/hide-solo", {}],
  ["branch", 2, "fix/tab-order", {}],
  ["branch", 2, "main", {}],
  ["branch", 2, "release/0.5", {}],
  ["section", 0, "STASHES", { count: 1, icon: "stash" }],
  ["stash", 1, "On fix/tab-order: tab drag ghost", {}],
  ["section", 0, "TAGS", { count: 2, icon: "tag" }],
  ["tag", 1, "v0.6.0-rc1", {}],
  ["tag", 1, "v0.5.1", {}],
];
// state: { hover: rowIndex, hidden: [rowIndex], solo: [rowIndex], soloDims: bool, showAll: bool,
// style: "A"|"B"|"C", menuMark: rowIndex }
function leftPanel(w, h, state = {}) {
  const st = state.style || "A";
  const showAll = state.showAll;
  const filterW = w - 10 - 36 - (showAll ? 62 : 0);
  let out = `<div class="abs" style="left:0;top:0;width:${w}px;height:${h}px;background:${T.leftPanel};border-right:1px solid ${T.border};overflow:hidden">`;
  out += `<div class="abs" style="left:10px;top:10px;width:${filterW}px;height:30px;border-radius:7px;border:1px solid ${T.border};background:${T.background};display:flex;align-items:center;gap:8px;padding:0 10px;font-size:12.5px;color:${T.muted}">${icon("filter", 14, 2, T.muted)}Filter</div>`;
  if (showAll) out += `<div class="abs" style="left:${10 + filterW + 8}px;top:10px;height:30px;display:flex;align-items:center;font-size:12px;font-weight:500;color:${T.accent}">Show all</div>`;
  out += `<div class="abs" style="left:${w - 30}px;top:15px;width:20px;height:20px;border-radius:5px;display:flex;align-items:center;justify-content:center">${icon("sidebarLeft", 16, 1.8, T.muted)}</div>`;
  let y = 48;
  PANEL_ROWS.forEach((r, ix) => {
    const [kind, depth, label, x = {}] = r;
    const hidden = (state.hidden || []).includes(ix), solo = (state.solo || []).includes(ix);
    const hover = state.hover === ix, mark = state.menuMark === ix;
    const dimByThis = hidden || (state.soloDims && (state.solo || []).length && kind === "branch" && !solo);
    let bg = hover ? "rgba(255,255,255,0.05)" : "transparent";
    if (state.selected === ix) bg = rgba(T.accent, 0.14);
    const base = `position:absolute;left:0;top:${y}px;width:${w}px;height:28px;display:flex;align-items:center;gap:7px;padding-right:10px;background:${bg};`;
    if (kind === "section") {
      out += `<div style="${base}padding-left:8px;border-top:1px solid ${T.separator}">${icon("chevDown", 12, 2.4, T.muted)}${icon(x.icon, 15, 1.8, T.muted)}<div style="flex:1;font-size:11.5px;font-weight:600">${label}</div><div style="min-width:22px;height:18px;padding:0 6px;border-radius:9px;background:${T.chip};font-size:11px;font-weight:600;display:flex;align-items:center;justify-content:center">${x.count}</div></div>`;
    } else if (kind === "folder") {
      out += `<div style="${base}padding-left:${depth * 16 - 13}px;font-size:12.5px;color:${T.muted}"><div style="display:flex;align-items:center;gap:2px">${icon("chevDown", 11, 2.6, T.muted)}${icon(x.cloud ? "cloud" : "folder", 14, 1.8, T.muted)}</div><div class="trunc" style="flex:1">${label}</div></div>`;
    } else {
      const ic = kind === "tag" ? "tag" : kind === "stash" ? "stash" : "branch";
      const op = dimByThis ? "opacity:0.42;" : "";
      let tail = "";
      if (x.ahead || x.behind) {
        tail += `<div style="display:flex;gap:6px;align-items:center;font-size:11px;font-weight:500;color:${T.muted};${op}">${x.ahead ? `<span style="display:flex;align-items:center;gap:2px">${icon("up", 11, 2.6, T.muted)}${x.ahead}</span>` : ""}${x.behind ? `<span style="display:flex;align-items:center;gap:2px">${icon("down", 11, 2.6, T.muted)}${x.behind}</span>` : ""}</div>`;
      }
      if (x.checked) tail += `<div style="${op}">${icon("tick", 14, 2.8, T.accent)}</div>`;
      const cut = hover ? "#2a2d34" : T.leftPanel;
      if (kind === "branch") {
        if (hidden) tail += glyph(st, "hidden", 14, T.muted, cut);
        else if (solo) tail += glyph(st, "solo", 14, T.accent, cut);
        else if (hover) tail += glyph(st, "eye", 14, T.text, cut);
      }
      out += `<div style="${base}padding-left:${depth * 16}px;font-size:12.5px;${x.checked ? "font-weight:600;" : ""}">
        <div style="display:flex;align-items:center;gap:7px;flex:1;min-width:0;${op}">${icon(ic, 13, 2, T.muted)}<div class="trunc" style="flex:1">${esc(label)}</div></div>${tail}</div>`;
      if (mark) out += `<div class="abs" style="left:0;top:${y}px;width:${w}px;height:28px;background:${rgba(T.accent, 0.14)};border:1px solid ${rgba(T.accent, 0.7)}"></div>`;
    }
    y += 28;
  });
  out += `</div>`;
  return out;
}

// ---------------------------------------------------------------- the graph view
const COLS = { LABEL_W: 184, AUTHOR_W: 132, DATE_W: 104, SHA_W: 68, META_W: 108, RIGHT_PAD: 14, MESSAGE_MIN: 160 };
const LAID = layout(COMMITS);

// Plans the columns of a centre `w` wide (graph/columns.rs).
function plan(w, laid = LAID) {
  const wideMin = 184 + 72 + 160 + 132 + 104 + 68 + 14;
  const mode = w >= wideMin ? "wide" : "compact";
  const graph = Math.min(240, Math.max(72, laid.lanes * G.LANE_W + 2 * G.PAD));
  const labels = COLS.LABEL_W;
  const meta = mode === "wide" ? COLS.AUTHOR_W + COLS.DATE_W + COLS.SHA_W : COLS.META_W;
  const message = w - labels - graph - meta - COLS.RIGHT_PAD;
  const edges = mode === "wide"
    ? [labels, labels + graph, labels + graph + message, labels + graph + message + COLS.AUTHOR_W, labels + graph + message + COLS.AUTHOR_W + COLS.DATE_W]
    : [labels, labels + graph, labels + graph + message];
  return { mode, labels, graph, message, meta, edges };
}

// The labels column of a row: the chips that fit and a "+N" chip (graph/columns.rs fit_labels,
// simplified: the chips in order while they fit, the last one cut).
function labelsCell(labels, lane, width, opts = {}) {
  if (!labels || !labels.length) return "";
  const room = width - 16;
  let used = 0, shown = [], hidden = 0;
  labels.forEach((l, i) => {
    const w = chipW(l[0]);
    const rest = labels.length - i - 1;
    const need = used + (shown.length ? 4 : 0) + w + (rest ? 4 + 30 : 0);
    if (hidden || (need > room && shown.length)) { hidden++; return; }
    shown.push([l, Math.min(w, room - used - (shown.length ? 4 : 0) - (rest ? 34 : 0))]);
    used += (shown.length > 1 ? 4 : 0) + w;
  });
  let s = `<div class="abs" style="left:0;top:0;width:${width}px;height:34px;display:flex;align-items:center;gap:4px;padding:0 8px;overflow:hidden">`;
  for (const [l, w] of shown) s += chip(l[0], l[1], lane, w);
  if (hidden) s += moreChip(hidden) + (opts.moreHover ? "" : "");
  return s + "</div>";
}

// opts: { w, h, rows (number to draw), selected (commit id), restLines: alpha or 0, edgeState:
// { index, kind: "hover"|"held" }, labelDim: [names], hiddenLanes }
function graphView(opts) {
  const laid = opts.laid || LAID;
  const p = plan(opts.w, laid);
  const H = opts.h;
  let s = `<div class="abs" style="left:${opts.x || 0}px;top:${opts.y || 0}px;width:${opts.w}px;height:${H}px;background:${T.centre};overflow:hidden">`;
  let top = 0;
  if (p.mode === "wide") {
    const cell = (x, w, l, pl) => `<div class="abs trunc" style="left:${x}px;top:0;width:${w}px;height:30px;line-height:30px;padding-left:${pl}px">${l}</div>`;
    const a = p.labels + p.graph + p.message;
    s += `<div class="abs" style="left:0;top:0;width:${opts.w}px;height:30px;background:${T.centre};border-bottom:1px solid ${T.border};color:${T.muted};font-size:11.5px;font-weight:600">
      ${cell(0, p.labels, "Branch / tag", 12)}${cell(p.labels, p.graph, "Graph", 8)}${cell(p.labels + p.graph, p.message, "Commit message", 12)}${cell(a, COLS.AUTHOR_W, "Author", 8)}${cell(a + COLS.AUTHOR_W, COLS.DATE_W, "Date", 8)}${cell(a + COLS.AUTHOR_W + COLS.DATE_W, COLS.SHA_W, "SHA", 8)}</div>`;
    top = 30;
  }
  const rows = laid.rows.slice(0, Math.ceil((H - top) / G.ROW_H) + 1);
  rows.forEach((r, i) => {
    const y = top + i * G.ROW_H, c = r.c, lane = LANES[r.col];
    const sel = opts.selected === c.id;
    const dim = opts.dimRows && opts.dimRows.includes(c.id);
    s += `<div class="abs" style="left:0;top:${y}px;width:${opts.w}px;height:34px;${sel ? `background:${rgba(T.accent, 0.17)};` : ""}${dim ? "opacity:0.32;" : ""}">`;
    if (opts.hoverRow === c.id && !sel) s += `<div class="abs" style="inset:0;background:rgba(230,232,236,0.04)"></div>`;
    const nx = laneX(r.node);
    s += `<div class="abs" style="left:${p.labels + nx}px;top:0;right:0;height:34px;background:${rgba(lane, 0.075)}"></div>`;
    s += labelsCell(c.labels, lane, p.labels);
    // A stash's form: opts.stashFor(row, index) may give { tiny: {...} } or head options.
    const form = c.stash ? (opts.stashFor ? opts.stashFor(r, i) : opts.stashForm || {}) : null;
    const tiny = form && form.tiny ? tinyStash({ ...form.tiny, colour: lane, scale: opts.scale || 1 }) : null;
    s += `<div class="abs" style="left:${p.labels}px;top:0;width:${p.graph}px;height:34px;overflow:hidden"><svg class="abs" width="${p.graph}" height="34" style="left:0;top:0">${rowLines(r, p.graph, !!(c.labels && c.labels.length), tiny ? tiny.from : undefined)}</svg>`;
    if (tiny) s += `<svg class="abs" width="${p.graph}" height="34" style="left:0;top:0"><g transform="translate(${nx},0)">${tiny.svg}</g></svg>`;
    else if (c.stash) s += `<svg class="abs" width="${p.graph}" height="34" style="left:0;top:0"><g transform="translate(${nx},0)">${stashHead({ bottom: 23, colour: lane, scale: opts.scale || 1, ...form })}</g></svg>`;
    else if (r.merge) s += `<div class="abs" style="left:${nx - 7.5}px;top:${9.5}px;width:15px;height:15px;border-radius:50%;background:${T.centre};display:flex;align-items:center;justify-content:center"><div style="width:10px;height:10px;border-radius:50%;background:${lane}"></div></div>`;
    else s += avatarNode(c.who, lane, nx - 13, 4);
    s += `</div>`;
    const mx = p.labels + p.graph;
    const msgColour = r.merge || c.stash ? T.muted : T.text;
    const badge = c.stash ? `<span style="flex:none;padding:1px 6px;border-radius:4px;background:${T.chip};color:${T.text};font-family:var(--mono);font-size:11px">STASH</span>` : "";
    s += `<div class="abs" style="left:${mx}px;top:0;width:${p.message}px;height:34px;padding-left:12px;display:flex;align-items:center;gap:8px;font-size:12.5px;color:${msgColour};overflow:hidden">${badge}<span class="trunc">${esc(c.s)}</span></div>`;
    const ax = mx + p.message;
    if (p.mode === "wide") {
      const who = PEOPLE[c.who];
      s += `<div class="abs" style="left:${ax}px;top:0;width:${COLS.AUTHOR_W}px;height:34px;padding-left:8px;display:flex;align-items:center;gap:7px;font-size:12px;color:${T.muted}">${disc(c.who, 18, 8)}<span class="trunc">${who.name}</span></div>`;
      s += `<div class="abs trunc" style="left:${ax + COLS.AUTHOR_W}px;top:0;width:${COLS.DATE_W}px;height:34px;line-height:34px;padding-left:8px;font-size:12px;color:${T.muted}">${c.d}</div>`;
      s += `<div class="abs" style="left:${ax + COLS.AUTHOR_W + COLS.DATE_W}px;top:0;width:${COLS.SHA_W}px;height:34px;line-height:34px;padding-left:8px;font-family:var(--mono);font-size:11.5px;color:${T.muted};white-space:nowrap;overflow:hidden">${c.sha}</div>`;
    } else {
      s += `<div class="abs trunc" style="left:${ax}px;top:0;width:${COLS.META_W}px;height:34px;line-height:34px;text-align:right;font-size:12px;color:${T.muted}">${c.d}</div>`;
    }
    s += `</div>`;
  });
  // The resting lines of the column edges: 1 pt in the border colour, the full height of the
  // view, on the pixel left of the edge.
  if (opts.restAlpha) {
    p.edges.forEach((x) => {
      s += `<div class="abs" style="left:${x - 1}px;top:0;width:1px;height:${H}px;background:${rgba(T.border, 1)};opacity:${opts.restAlpha}"></div>`;
    });
  }
  if (opts.edgeState) {
    const x = p.edges[opts.edgeState.index];
    const col = opts.edgeState.kind === "held" ? T.accent : rgba(T.accent, 0.6);
    s += `<div class="abs" style="left:${x - 1}px;top:0;width:2px;height:${H}px;background:${col}"></div>`;
  }
  s += `</div>`;
  return { html: s, plan: p };
}

// ---------------------------------------------------------------- the details panel (shell/commit_details)
function detailsPanel(w, h, opts = {}) {
  const c = COMMITS.find((x) => x.id === (opts.commit || "a1"));
  const lane = LANES[LAID.rows.find((r) => r.c.id === c.id).col];
  const who = PEOPLE[c.who];
  let s = `<div class="abs" style="left:0;top:0;width:${w}px;height:${h}px;background:${T.rightPanel};border-left:1px solid ${T.border};overflow:hidden">`;
  s += `<div class="abs" style="left:0;top:0;width:${w}px;height:44px;border-bottom:1px solid ${T.border};display:flex;align-items:center;justify-content:space-between;padding-left:16px;padding-right:40px">
    <div style="display:flex;align-items:center;gap:8px"><span style="font-size:12px;color:${T.muted}">Commit</span><span style="padding:2px 7px;border-radius:5px;background:${T.leftPanel};border:1px solid ${T.border};font-family:var(--mono);font-size:12px">${c.sha}</span></div>
    <span style="font-size:12px;color:${T.muted}">${c.d}</span></div>
    <div class="abs" style="left:${w - 28}px;top:12px;width:20px;height:20px;border-radius:5px;display:flex;align-items:center;justify-content:center">${icon("sidebarRight", 16, 1.8, T.muted)}</div>`;
  let y = 44;
  if (opts.labelsRow) { s += opts.labelsRow(y); y += opts.labelsRowH; }
  s += `<div class="abs" style="left:16px;top:${y + 16}px;display:flex;align-items:center;gap:12px">
    <div style="position:relative;width:44px;height:44px"><div class="abs" style="left:-4px;top:-4px;width:52px;height:52px;border-radius:50%;border:2px solid ${lane}"></div>${disc(c.who, 44, 15)}</div>
    <div><div style="font-size:14px;font-weight:600">${who.name}</div><div style="font-size:12px;color:${T.muted}">${who.name.split(" ")[0].toLowerCase()}@demo.example</div></div></div>`;
  y += 16 + 44 + 12;
  s += `<div class="abs" style="left:16px;top:${y}px;width:${w - 32}px;padding:12px 14px;border-radius:8px;background:${T.leftPanel};border:1px solid ${T.border}">
    <div style="font-size:14px;font-weight:600;line-height:1.45">${esc(c.s)}</div>
    ${c.id === "a1" ? `<div style="margin-top:8px;font-size:12.5px;line-height:1.55;color:${T.body}">A hidden branch keeps its row in the left panel, drawn dimmed, so that it can be shown again.<br><br>Co-authored-by: Claude Opus 5.5</div>` : ""}</div>`;
  y += c.id === "a1" ? 150 : 62;
  const g = (l, v) => `<div style="display:flex;gap:12px;align-items:baseline"><div style="width:64px;text-align:right;color:${T.muted}">${l}</div><div>${v}</div></div>`;
  s += `<div class="abs" style="left:16px;top:${y + 14}px;display:flex;flex-direction:column;gap:8px;font-size:12px">${g("Commit", `<span class="mono" style="font-size:11px">${c.sha}e2a07f51c9d3b8846a1f0c27de5</span>`)}${g("Parent", `<span class="mono" style="font-size:11.5px;color:${T.link};padding:1px 6px;border:1px solid ${T.border};border-radius:5px">${COMMITS.find((x) => x.id === c.p[0]).sha}</span>`)}${g("Author", who.name)}${g("Date", { a1: "15 December 2026, 10:41", a9: "14 December 2026, 16:05" }[c.id] || "15 December 2026")}</div>`;
  y += 14 + 4 * 24 + 14;
  s += `<div class="abs" style="left:0;top:${y}px;width:${w}px;padding:10px 16px;border-top:1px solid ${T.border};border-bottom:1px solid ${T.border};font-size:12px;display:flex;gap:14px"><span><span style="color:${T.added}">●</span> ${c.id === "a1" ? 1 : 0} added</span><span><span style="color:${T.modified}">●</span> ${c.id === "a1" ? 3 : 2} modified</span><span><span style="color:${T.deleted}">●</span> 0 deleted</span></div>`;
  y += 38; s += filesHeading(w, y, c.id === "a1" ? 4 : 2);
  const files = c.id === "a1" ? ["src/panel/branch_rows.rs", "src/panel/icons.rs", "src/graph/rows.rs", "src/graph/hidden.rs"] : ["src/blame/gutter.rs", "src/blame/limits.rs"];
  files.forEach((f, i) => {
    const parts = f.split("/");
    s += `<div class="abs" style="left:0;top:${y + 36 + i * 28}px;width:${w}px;height:28px;padding:0 16px;display:flex;align-items:center;gap:8px;font-size:12.5px"><span style="color:${i === 3 && c.id === "a1" ? T.added : T.modified}">●</span><span class="trunc"><span style="color:${T.muted}">${parts.slice(0, -1).join("/")}/</span>${parts[parts.length - 1]}</span></div>`;
  });
  s += `</div>`;
  return s;
}

// ---------------------------------------------------------------- a whole window
// parts: { w, h, left: w|0, right: w|0 (0 = the 28 pt strip), centre(x, y, w, h) -> html,
// leftState, status }
function windowHtml(o) {
  const top = 28 + 40 + 60, bodyH = o.h - top - 26;
  const lw = o.left ?? 240, rw = o.right ?? 380;
  const cw = o.w - lw - rw;
  let s = `<div class="abs" style="left:${o.x || 0}px;top:${o.y || 0}px;width:${o.w}px;height:${o.h}px;background:${T.background};overflow:hidden;border-radius:10px">`;
  s += titleBar(o.w) + tabBar(o.w, 28) + toolbar(o.w, 68);
  s += `<div class="abs" style="left:0;top:${top}px;width:${lw}px;height:${bodyH}px">${o.leftHtml ? o.leftHtml(lw, bodyH) : leftPanel(lw, bodyH, o.leftState || {})}</div>`;
  s += `<div class="abs" style="left:${lw}px;top:${top}px;width:${cw}px;height:${bodyH}px;overflow:hidden">${o.centre(cw, bodyH)}</div>`;
  s += `<div class="abs" style="left:${lw + cw}px;top:${top}px;width:${rw}px;height:${bodyH}px">${o.rightHtml ? o.rightHtml(rw, bodyH) : detailsPanel(rw, bodyH, o.details || {})}</div>`;
  if (o.overlay) s += o.overlay({ top, lw, cw, rw, bodyH });
  s += statusBar(o.w, o.h - 26, o.status || "");
  s += `</div>`;
  return s;
}

// Panel divider lines. side "leftPane" = the strip is inside the pane on the left of the edge
// (shell/divider/handle.rs: a 6 pt strip along the pane's inner edge, its 2 pt line in the middle).
function paneHandleLine(edgeX, paneOnLeft, kind, h) {
  const strip = paneOnLeft ? edgeX - 6 : edgeX;
  const col = kind === "held" ? T.accent : rgba(T.accent, 0.6);
  return `<div class="abs" style="left:${strip + 2}px;top:0;width:2px;height:${h}px;background:${col}"></div>`;
}

// The heading of the details panel's file list (shell/commit_details/view.rs ~233): 36 high.
function filesHeading(w, y, n = 4) {
  return `<div class="abs" style="left:0;top:${y}px;width:${w}px;height:36px;padding:0 16px;display:flex;align-items:center;justify-content:space-between;font-size:12px;color:${T.muted}"><span>${n} files</span><span style="display:flex;gap:2px;padding:2px;border-radius:7px;background:${T.leftPanel};font-size:11px"><span style="padding:3px 8px;border-radius:5px;background:${T.chip};color:${T.text}">Path</span><span style="padding:3px 8px">Tree</span></span></div>`;
}

// ---------------------------------------------------------------- the file history screen (history/)
const HISTORY = [
  ["MO", "Draw the crossed eye for hidden bra…", "4be91c0", "Dec 15, 2026 · Mira Okafor"],
  ["TL", "Let the blame gutter grow to 400", "61c0aa4", "Dec 14, 2026 · Teo Lindqvist"],
  ["TL", "Draw the gutter's resting line", "8d1b7e2", "Dec 13, 2026 · Teo Lindqvist"],
  ["AR", "Fix the divider's double-click re…", "d2c48b1", "Dec 11, 2026 · Ana Ruiz"],
  ["MO", "Save the panel sizes once for all…", "19b3f5e", "Dec 10, 2026 · Mira Okafor"],
  ["SP", "Shrink panels in a narrow window", "aa07d34", "Dec 10, 2026 · Sam Patel"],
  ["NB", "Add the shared divider", "c4d90b7", "Dec 8, 2026 · Noor Bakir"],
  ["TL", "Give the history list a draggable…", "0b8e3a5", "Dec 8, 2026 · Teo Lindqvist"],
  ["SP", "Start the 0.5.1 fix round", "e71a6d0", "Dec 1, 2026 · Sam Patel"],
];
const CODE = [
  ["TL", 4, "61c0aa4", "1d", "/// The blame gutter: one entry per run of lines."],
  [null, 4, "", "", "pub struct Gutter {"],
  [null, 4, "", "", "    width: f32,"],
  ["SP", 6, "aa07d34", "5d", "    min: f32,"],
  [null, 6, "", "", "    max: f32,"],
  ["TL", 4, "61c0aa4", "1d", "}"],
  [null, 4, "", "", ""],
  ["NB", 1, "c4d90b7", "1w", "impl Gutter {"],
  [null, 1, "", "", "    /// The width the gutter is drawn at, between its limits."],
  [null, 1, "", "", "    pub fn shown(&self, room: f32) -> f32 {"],
  ["TL", 2, "8d1b7e2", "2d", "        let code_min = NUM_W + TEXT_PAD_L + CODE_MIN;"],
  [null, 2, "", "", "        let most = (room - code_min).max(self.min);"],
  [null, 2, "", "", "        self.width.clamp(self.min, most.min(self.max))"],
  ["NB", 1, "c4d90b7", "1w", "    }"],
  [null, 1, "", "", ""],
  ["MO", 3, "19b3f5e", "5d", "    /// A double-click puts the gutter back to 216."],
  [null, 3, "", "", "    pub fn reset(&mut self) {"],
  [null, 3, "", "", "        self.width = DEFAULT_W;"],
  [null, 3, "", "", "    }"],
  ["NB", 1, "c4d90b7", "1w", "}"],
  [null, 1, "", "", ""],
  ["AR", 5, "d2c48b1", "4d", "const DEFAULT_W: f32 = 216.;"],
  [null, 5, "", "", "const MIN_W: f32 = 140.;"],
  [null, 5, "", "", "const MAX_W: f32 = 400.;"],
  ["SP", 6, "e71a6d0", "2w", ""],
  [null, 6, "", "", "// The end."],
];
// opts: { listW (304), gutterW (216), restLines (bool), selected: index }
function historyView(w, h, opts = {}) {
  const listW = opts.listW ?? 304, gw = opts.gutterW ?? 216;
  let s = `<div class="abs" style="left:0;top:0;width:${w}px;height:${h}px;background:${T.centre};overflow:hidden">`;
  // Header, 46 high.
  s += `<div class="abs" style="left:0;top:0;width:${w}px;height:46px;border-bottom:1px solid ${T.border};display:flex;align-items:center;gap:12px;padding-left:14px;font-size:13px">
    ${icon("history", 15, 1.8, T.muted)}<span style="font-weight:600">File history</span><span style="color:${T.muted}">src/blame/<span style="color:${T.text}">gutter.rs</span></span></div>`;
  s += `<div class="abs" style="left:${Math.round(w / 2) - 72}px;top:7px;height:32px;display:flex;gap:2px;padding:3px;border-radius:8px;border:1px solid ${T.border};background:${T.leftPanel};font-size:12.5px"><span style="padding:5px 12px;color:${T.muted}">Diff view</span><span style="padding:5px 12px;border-radius:6px;background:${T.chip}">File view</span></div>`;
  s += `<div class="abs" style="left:${w - 150}px;top:0;height:46px;display:flex;align-items:center;gap:8px;font-size:12.5px"><span style="width:14px;height:14px;border-radius:3px;background:${T.accent};color:${T.onAccent};font-size:10px;display:flex;align-items:center;justify-content:center;font-weight:700">✓</span>Show blame<span style="width:1px;height:22px;background:${T.border};margin:0 4px"></span><span style="font-size:15px;color:${T.muted}">✕</span></div>`;
  // The list, 304 wide, border on its right.
  const top = 46;
  s += `<div class="abs" style="left:0;top:${top}px;width:${listW}px;height:${h - top}px;border-right:1px solid ${T.border};overflow:hidden">`;
  s += `<div class="abs" style="left:0;top:0;width:${listW}px;height:54px;padding:0 14px;display:flex;align-items:center;font-size:12px;font-weight:600">Uncommitted changes</div>`;
  HISTORY.forEach((r, i) => {
    const y = 54 + i * 54, sel = (opts.selected ?? 1) === i;
    const ring = LANES[[0, 4, 4, 5, 0, 0, 0, 2, 0][i]];
    s += `<div class="abs" style="left:0;top:${y}px;width:${listW - 1}px;height:54px;padding:0 12px;display:flex;align-items:center;gap:10px;${sel ? `background:${rgba(T.accent, 0.17)}` : ""}">
      <div style="width:28px;height:28px;border-radius:50%;border:2px solid ${ring};background:${T.centre};display:flex;align-items:center;justify-content:center;flex:none">${disc(r[0], 20, 8.5)}</div>
      <div style="flex:1;min-width:0;display:flex;flex-direction:column;gap:2px"><div class="trunc" style="font-size:13px;font-weight:600">${esc(r[1])}</div><div class="trunc" style="font-size:12px;color:${sel ? T.body : T.muted}">${r[3]}</div></div>
      <div class="mono" style="align-self:flex-start;margin-top:11px;font-size:11.5px;color:${T.muted}">${r[2]}</div></div>`;
  });
  s += `</div>`;
  // The file view.
  const fx = listW;
  const fw = w - listW;
  s += `<div class="abs" style="left:${fx}px;top:${top}px;width:${fw}px;height:46px;border-bottom:1px solid ${T.border};display:flex;align-items:center;gap:12px;padding:0 14px;font-size:13px">
    <span class="mono" style="padding:3px 8px;border-radius:6px;border:1px solid ${T.border};font-size:12px">61c0aa4</span><span class="trunc" style="font-weight:600;flex:1">Let the blame gutter grow to 400</span><span style="font-size:12px;color:${T.muted}">Teo Lindqvist · Dec 14, 2026</span></div>`;
  s += `<div class="abs" style="left:${fx}px;top:${top + 46}px;width:${fw}px;height:34px;border-bottom:1px solid ${T.border};display:flex;align-items:center;gap:16px;padding:0 14px;font-size:12px"><span style="display:flex;gap:7px;align-items:center"><span style="width:13px;height:13px;border-radius:3px;border:1px solid ${T.inputBorder}"></span>Detect moved lines</span><span style="display:flex;gap:7px;align-items:center"><span style="width:13px;height:13px;border-radius:3px;border:1px solid ${T.inputBorder}"></span>Detect copied lines</span></div>`;
  const by = top + 46 + 34;
  let run = 0, prev = null;
  CODE.forEach((l, i) => {
    const y = by + 6 + i * 20;
    if (l[0]) { run++; prev = l; }
    const selected = (l[0] ? l[2] : null) === "61c0aa4" || (!l[0] && prev && prev[2] === "61c0aa4");
    const bg = selected ? T.blameSelected : run % 2 ? T.blameOdd : T.blameEven;
    s += `<div class="abs" style="left:${fx}px;top:${y}px;width:${gw}px;height:20px;background:${bg};${l[0] ? `border-top:1px solid ${T.border};` : ""}"></div>`;
    s += `<div class="abs" style="left:${fx + gw - 3}px;top:${y}px;width:3px;height:20px;background:${LANES[l[1]]}"></div>`;
    if (l[0]) {
      const who = PEOPLE[l[0]].name;
      s += `<div class="abs" style="left:${fx + 10}px;top:${y}px;width:${gw - 21}px;height:20px;display:flex;align-items:center;gap:6px;font-size:12px">${disc(l[0], 16, 7)}<span class="trunc" style="flex:1">${who}</span><span style="width:50px;color:${T.muted}">${l[3]} ago</span><span class="mono" style="width:46px;font-size:11.5px;color:${T.muted}">${l[2]}</span></div>`;
    }
    s += `<div class="abs mono" style="left:${fx + gw}px;top:${y}px;width:48px;height:20px;line-height:20px;text-align:right;padding-right:8px;font-size:11.5px;color:${T.muted}">${i + 1}</div>`;
    s += `<div class="abs mono" style="left:${fx + gw + 54}px;top:${y}px;height:20px;line-height:20px;font-size:12.5px;white-space:pre">${esc(l[4])}</div>`;
  });
  if (opts.restLines) {
    // The gutter's edge: the decided 1 pt line, drawn on the first pixel past the gutter's band.
    s += `<div class="abs" style="left:${fx + gw}px;top:${by}px;width:1px;height:${h - by}px;background:${T.border}"></div>`;
  }
  if (opts.gutterState) s += `<div class="abs" style="left:${fx + gw - 6 + 2}px;top:${by}px;width:2px;height:${h - by}px;background:${opts.gutterState === "held" ? T.accent : rgba(T.accent, 0.6)}"></div>`;
  if (opts.listState) s += `<div class="abs" style="left:${listW - 6 + 2}px;top:${top}px;width:2px;height:${h - top}px;background:${opts.listState === "held" ? T.accent : rgba(T.accent, 0.6)}"></div>`;
  s += `</div>`;
  return s;
}

// Little markers above a picture, pointing at x positions: [[x, text], ...].
function markers(list, y, colour = T.accent) {
  return list.map(([x, t]) => `<div class="abs" style="left:${x - 5}px;top:${y}px;width:0;height:0;border-left:5px solid transparent;border-right:5px solid transparent;border-top:7px solid ${colour}"></div><div class="abs" style="left:${x + 7}px;top:${y - 6}px;font-size:11px;color:${colour};white-space:nowrap">${t}</div>`).join("");
}

// ---------------------------------------------------------------- the one-column graph (graph/view/narrow.rs)
// 44 wide with its border, 4 pt padding on top, a 2 pt grey line at x 21, nodes centred on x 22.
// rows: [kind, who|null, lane] with kind commit | merge | stash. `stash(lane, row)` returns the
// SVG of the stash node; null draws today's dashed square.
function narrowStrip(rows, stash, opts = {}) {
  const H = 4 + rows.length * 34;
  let s = `<div class="abs" style="left:0;top:0;width:44px;height:${H}px;background:${T.centre};border-right:1px solid ${T.border}">`;
  rows.forEach(([kind, who, lane], i) => {
    const y = 4 + i * 34, col = LANES[lane];
    let upEnd = 17, downStart = 17;
    let node = "";
    if (kind === "commit") node = `<div class="abs" style="left:9px;top:4px;width:26px;height:26px;border-radius:50%;background:${T.centre};display:flex;align-items:center;justify-content:center"><div style="width:22px;height:22px;border-radius:50%;border:2px solid ${col};background:${T.centre};padding:1.5px;display:flex">${disc(who, 15, 8)}</div></div>`;
    else if (kind === "merge") node = `<div class="abs" style="left:15px;top:10px;width:14px;height:14px;border-radius:50%;background:${T.centre};display:flex;align-items:center;justify-content:center"><div style="width:10px;height:10px;border-radius:50%;background:${col}"></div></div>`;
    else if (!stash) node = `<div class="abs" style="left:14px;top:9px;width:16px;height:16px;border-radius:50%;background:${T.centre};display:flex;align-items:center;justify-content:center"><div style="width:12px;height:12px;border-radius:3px;border:2px dashed ${col};background:${T.centre}"></div></div>`;
    else {
      const st = stash(col);
      upEnd = st.upEnd; downStart = st.downStart;
      node = `<svg class="abs" width="44" height="34" style="left:0;top:0"><g transform="translate(22,0)">${st.svg}</g></svg>`;
    }
    s += `<div class="abs" style="left:0;top:${y}px;width:43px;height:34px">`;
    if (i > 0) s += `<div class="abs" style="left:21px;top:0;width:2px;height:${upEnd}px;background:${T.inputBorder}"></div>`;
    s += `<div class="abs" style="left:21px;top:${downStart}px;width:2px;height:${34 - downStart}px;background:${T.inputBorder}"></div>`;
    s += node + `</div>`;
  });
  return s + `</div>`;
}

// ---------------------------------------------------------------- the right-click menu (overlay/menu_view.rs)
// At least 200 wide, 5 pt padding, chip background, input-border ring, radius 8, items 28 high
// with 10 pt sides and radius 5, 13 pt text; the highlighted item is the accent at 0.18.
function contextMenu(items, x, y) {
  let s = `<div class="abs" style="left:${x}px;top:${y}px;min-width:200px;padding:5px;background:${T.chip};border:1px solid ${T.inputBorder};border-radius:8px;box-shadow:0 10px 15px -3px rgba(0,0,0,.35),0 4px 6px -4px rgba(0,0,0,.35)">`;
  for (const it of items) {
    if (it === "-") { s += `<div style="height:1px;margin:4px 6px;background:${T.inputBorder}"></div>`; continue; }
    const [label, state, icon] = it; // icon: HTML drawn at the left of the text, or nothing
    s += `<div style="height:28px;padding:0 10px;border-radius:5px;display:flex;align-items:center;gap:8px;font-size:13px;white-space:nowrap;color:${state === "off" ? T.muted : T.text};${state === "hi" ? `background:${rgba(T.accent, 0.18)}` : ""}">${icon ? `<span style="display:flex;${state === "off" ? "opacity:.6" : ""}">${icon}</span>` : ""}${label}</div>`;
  }
  return s + `</div>`;
}
// A pointer, our own drawing.
function pointer(x, y) {
  return `<svg class="abs" style="left:${x}px;top:${y}px" width="14" height="20" viewBox="0 0 14 20"><path d="M1 1V16L4.8 12.4L7.4 18.4L9.8 17.4L7.2 11.6H12.4Z" fill="#fff" stroke="#000" stroke-width="1" stroke-linejoin="round"/></svg>`;
}
