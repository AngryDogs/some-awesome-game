// Fits a hull's hit circles (and its shield ellipse) to its model's top-down silhouette,
// placed as the game places the model (src/models.rs ship_transform), and writes them into
// assets/data/game_data.json. Prints how much of the silhouette the circles cover.
//
//   node fit-colliders.mjs <hull id>...
//
// Circles are placed greedily: each one goes where it covers the most still-uncovered
// silhouette, as big as fits inside the silhouette (plus a small margin), until 97% is
// covered or there are 24 circles.

import { NodeIO } from '@gltf-transform/core';
import { ALL_EXTENSIONS } from '@gltf-transform/extensions';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const dataPath = path.join(here, '..', '..', 'assets', 'data', 'game_data.json');
const raw = fs.readFileSync(dataPath, 'utf8');
const data = JSON.parse(raw);
const manifest = JSON.parse(fs.readFileSync(path.join(here, '..', '..', 'assets', 'models', 'manifest.json'), 'utf8'));
const io = new NodeIO().registerExtensions(ALL_EXTENSIONS);

const PX = 4;            // grid cells per unit
const MARGIN = 0.35;     // circles reach this far past the silhouette
const MAX = 24, GOAL = 0.97, MIN_R = 0.9;

for (const id of process.argv.slice(2)) {
  const h = data.hulls.find(h => h.id === id);
  let lo = [1e9, 1e9], hi = [-1e9, -1e9];
  for (const a of h.art) for (const p of (a.pts || [])) { lo = [Math.min(lo[0], p[0]), Math.min(lo[1], p[1])]; hi = [Math.max(hi[0], p[0]), Math.max(hi[1], p[1])]; }
  const size = manifest[id].size, L = hi[0] - lo[0], W = hi[1] - lo[1];
  const sc = Math.sqrt(L * W / size[2]), cx = (lo[0] + hi[0]) / 2, cy = (lo[1] + hi[1]) / 2;
  const doc = await io.read(path.join(here, '..', '..', 'assets', 'models', `${id}.glb`));
  // Silhouette grid over x (length) and y (across), in ship units.
  const R = Math.max(L, W) * 0.8 + 4, N = Math.ceil(2 * R * PX);
  const g = new Uint8Array(N * N);
  const cell = (x, y) => [(x + R) * PX, (y + R) * PX];
  for (const node of doc.getRoot().listNodes()) {
    const mesh = node.getMesh(); if (!mesh) continue; const m = node.getWorldMatrix();
    for (const prim of mesh.listPrimitives()) {
      const pos = prim.getAttribute('POSITION'), idx = prim.getIndices(), v = [0, 0, 0], P = [];
      for (let i = 0; i < pos.getCount(); i++) { pos.getElement(i, v); P.push(cell(cx + (m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12]) * sc, cy + (m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14]) * sc)); }
      const n = idx ? idx.getCount() : P.length;
      for (let t = 0; t < n; t += 3) {
        const a = P[idx ? idx.getScalar(t) : t], b = P[idx ? idx.getScalar(t + 1) : t + 1], c = P[idx ? idx.getScalar(t + 2) : t + 2];
        const d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]); if (Math.abs(d) < 1e-9) continue;
        const x0 = Math.max(0, Math.floor(Math.min(a[0], b[0], c[0]))), x1 = Math.min(N - 1, Math.ceil(Math.max(a[0], b[0], c[0])));
        const y0 = Math.max(0, Math.floor(Math.min(a[1], b[1], c[1]))), y1 = Math.min(N - 1, Math.ceil(Math.max(a[1], b[1], c[1])));
        for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
          const l1 = ((b[1] - c[1]) * (x + .5 - c[0]) + (c[0] - b[0]) * (y + .5 - c[1])) / d, l2 = ((c[1] - a[1]) * (x + .5 - c[0]) + (a[0] - c[0]) * (y + .5 - c[1])) / d;
          if (l1 >= 0 && l2 >= 0 && l1 + l2 <= 1) g[y * N + x] = 1;
        }
      }
    }
  }
  // Distance (in cells) from each silhouette cell to the nearest empty cell (chamfer).
  const dist = new Float32Array(N * N);
  for (let i = 0; i < N * N; i++) dist[i] = g[i] ? 1e9 : 0;
  const D1 = 1, D2 = Math.SQRT2;
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) { const k = y * N + x; if (!g[k]) continue;
    if (x > 0) dist[k] = Math.min(dist[k], dist[k - 1] + D1); if (y > 0) dist[k] = Math.min(dist[k], dist[k - N] + D1);
    if (x > 0 && y > 0) dist[k] = Math.min(dist[k], dist[k - N - 1] + D2); if (x < N - 1 && y > 0) dist[k] = Math.min(dist[k], dist[k - N + 1] + D2); }
  for (let y = N - 1; y >= 0; y--) for (let x = N - 1; x >= 0; x--) { const k = y * N + x; if (!g[k]) continue;
    if (x < N - 1) dist[k] = Math.min(dist[k], dist[k + 1] + D1); if (y < N - 1) dist[k] = Math.min(dist[k], dist[k + N] + D1);
    if (x < N - 1 && y < N - 1) dist[k] = Math.min(dist[k], dist[k + N + 1] + D2); if (x > 0 && y < N - 1) dist[k] = Math.min(dist[k], dist[k + N - 1] + D2); }
  const total = g.reduce((s, v) => s + v, 0);
  const covered = new Uint8Array(N * N);
  let have = 0;
  const circles = [];
  while (circles.length < MAX && have / total < GOAL) {
    let best = null;
    for (let y = 0; y < N; y += 2) for (let x = 0; x < N; x += 2) {
      const k = y * N + x; if (!g[k]) continue;
      const r = Math.max(dist[k] / PX + MARGIN, MIN_R), rc = r * PX;
      let gain = 0;
      for (let yy = Math.max(0, Math.floor(y - rc)); yy <= Math.min(N - 1, Math.ceil(y + rc)); yy++)
        for (let xx = Math.max(0, Math.floor(x - rc)); xx <= Math.min(N - 1, Math.ceil(x + rc)); xx++) {
          const kk = yy * N + xx; if (g[kk] && !covered[kk] && (xx - x) ** 2 + (yy - y) ** 2 <= rc * rc) gain++;
        }
      if (!best || gain > best.gain) best = { x, y, r, gain };
    }
    if (!best || best.gain === 0) break;
    const rc = best.r * PX;
    for (let yy = Math.max(0, Math.floor(best.y - rc)); yy <= Math.min(N - 1, Math.ceil(best.y + rc)); yy++)
      for (let xx = Math.max(0, Math.floor(best.x - rc)); xx <= Math.min(N - 1, Math.ceil(best.x + rc)); xx++) {
        const kk = yy * N + xx; if (g[kk] && !covered[kk] && (xx - best.x) ** 2 + (yy - best.y) ** 2 <= rc * rc) { covered[kk] = 1; have++; }
      }
    circles.push([+((best.x + 0.5) / PX - R).toFixed(2), +((best.y + 0.5) / PX - R).toFixed(2), +best.r.toFixed(2)]);
  }
  // Shield: an ellipse round the silhouette's extent, with room to spare.
  let mn = [1e9, 1e9], mx = [-1e9, -1e9];
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) if (g[y * N + x]) { const X = x / PX - R, Y = y / PX - R; mn = [Math.min(mn[0], X), Math.min(mn[1], Y)]; mx = [Math.max(mx[0], X), Math.max(mx[1], Y)]; }
  h.colliders = circles;
  h.shield = { x: +((mn[0] + mx[0]) / 2).toFixed(2), y: +((mn[1] + mx[1]) / 2).toFixed(2), rx: +((mx[0] - mn[0]) / 2 * 1.3 + 2).toFixed(2), ry: +((mx[1] - mn[1]) / 2 * 1.3 + 2).toFixed(2) };
  console.log(`${id}: ${circles.length} circles cover ${(100 * have / total).toFixed(1)}% of the silhouette; shield ${JSON.stringify(h.shield)}`);
}
fs.writeFileSync(dataPath, JSON.stringify(data) + (raw.endsWith('\n') ? '\n' : ''));
