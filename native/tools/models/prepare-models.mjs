// Prepares downloaded Sketchfab models for the game: rotates each into the game's ship
// frame (+X bow, +Y up, +Z starboard), centres it, scales it to 1 unit along X, simplifies
// heavy meshes and shrinks textures. Output: assets/models/<name>.glb
//
//   cd tools/models && npm install && node prepare-models.mjs <folder with downloads> [names...]
//
// With names given, only those models are prepared (the others' entries in the manifest are
// kept). A model with a "file" entry in models.json is read from that path (relative to the
// download folder) instead: the game's own models, not from Sketchfab.
//
// The download folder holds <name>.glb files as listed in models.json (see README there).
// If it also holds a <name>/scene.gltf (Sketchfab's "glTF" download, unzipped), that is
// used instead: it keeps the author's full-size textures, where the GLB download has them
// shrunk to 1024 pixels.

import { NodeIO, getBounds } from '@gltf-transform/core';
import { ALL_EXTENSIONS } from '@gltf-transform/extensions';
import { weld, simplify, dedup, prune, textureCompress, compactPrimitive, normals, flatten, join, clearNodeTransform } from '@gltf-transform/functions';
import { MeshoptSimplifier } from 'meshoptimizer';
import sharp from 'sharp';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const models = JSON.parse(fs.readFileSync(path.join(here, 'models.json'), 'utf8'));
const source = process.argv[2];
const only = process.argv.slice(3);
const outDir = path.join(here, '..', '..', 'assets', 'models');
fs.mkdirSync(outDir, { recursive: true });
const io = new NodeIO().registerExtensions(ALL_EXTENSIONS);
await MeshoptSimplifier.ready;

const AXES = { '+x': [1, 0, 0], '-x': [-1, 0, 0], '+y': [0, 1, 0], '-y': [0, -1, 0], '+z': [0, 0, 1], '-z': [0, 0, -1] };
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

// Rotation taking the model's forward to +X and its up to +Y, as a quaternion.
function basisQuat(forward, up) {
  const f = AXES[forward], u = AXES[up], s = cross(f, u);
  // Rows of the rotation matrix are f, u, s (so R*f = X, R*u = Y, R*s = Z).
  const m = [f, u, s];
  const [m00, m01, m02] = m[0], [m10, m11, m12] = m[1], [m20, m21, m22] = m[2];
  const tr = m00 + m11 + m22;
  let x, y, z, w;
  if (tr > 0) {
    const k = Math.sqrt(tr + 1) * 2; w = 0.25 * k; x = (m21 - m12) / k; y = (m02 - m20) / k; z = (m10 - m01) / k;
  } else if (m00 > m11 && m00 > m22) {
    const k = Math.sqrt(1 + m00 - m11 - m22) * 2; w = (m21 - m12) / k; x = 0.25 * k; y = (m01 + m10) / k; z = (m02 + m20) / k;
  } else if (m11 > m22) {
    const k = Math.sqrt(1 + m11 - m00 - m22) * 2; w = (m02 - m20) / k; x = (m01 + m10) / k; y = 0.25 * k; z = (m12 + m21) / k;
  } else {
    const k = Math.sqrt(1 + m22 - m00 - m11) * 2; w = (m10 - m01) / k; x = (m02 + m20) / k; y = (m12 + m21) / k; z = 0.25 * k;
  }
  return [x, y, z, w];
}

// Drops triangles that repeat another triangle's corners exactly (any order). The
// duplicates fight over the same pixels and flicker as the ship moves. A material that
// had a front and a back copy of a face is made double-sided so the face stays visible
// from both sides.
function dedupTriangles() {
  return (doc) => {
    let removed = 0;
    // Across the whole model, in world space (separate parts can overlap exactly too).
    const seen = new Map();
    for (const node of doc.getRoot().listNodes()) {
      const mesh = node.getMesh();
      if (!mesh) continue;
      const m = node.getWorldMatrix();
      for (const prim of mesh.listPrimitives()) {
        const pos = prim.getAttribute('POSITION');
        const old = prim.getIndices();
        if (!old) continue;
        const idx = old.getArray();
        const v = [0, 0, 0];
        const key = (i) => {
          pos.getElement(i, v);
          const w = [0, 1, 2].map(r => m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2] + m[12 + r]);
          return w.map(x => Math.round(x * 1e4)).join(',');
        };
        const keep = [];
        let flipped = false;
        for (let t = 0; t < idx.length; t += 3) {
          const corners = [key(idx[t]), key(idx[t + 1]), key(idx[t + 2])];
          const k = [...corners].sort().join('|');
          if (seen.has(k)) {
            removed++;
            // Same corners, opposite winding: a back face.
            const first = seen.get(k);
            const rot = (a) => [a, [a[1], a[2], a[0]], [a[2], a[0], a[1]]].map(x => x.join('|'));
            if (!rot(first).includes(corners.join('|'))) flipped = true;
            continue;
          }
          seen.set(k, corners);
          keep.push(idx[t], idx[t + 1], idx[t + 2]);
        }
        if (keep.length !== idx.length) {
          const accessor = doc.createAccessor().setType('SCALAR').setArray(new Uint32Array(keep)).setBuffer(pos.getBuffer());
          prim.setIndices(accessor);
          if (flipped && prim.getMaterial()) prim.getMaterial().setDoubleSided(true);
        }
      }
    }
    if (removed) console.log(`  removed ${removed} duplicate triangles`);
  };
}

function sloppySimplify(ratio) {
  return (doc) => {
    for (const mesh of doc.getRoot().listMeshes()) for (const prim of mesh.listPrimitives()) {
      const pos = prim.getAttribute('POSITION');
      const positions = Float32Array.from(pos.getArray());
      const old = prim.getIndices();
      const indices = old ? Uint32Array.from(old.getArray()) : Uint32Array.from({ length: pos.getCount() }, (_, i) => i);
      const target = Math.max(3, Math.floor((indices.length * ratio) / 3) * 3);
      const [reduced] = MeshoptSimplifier.simplifySloppy(indices, positions, 3, null, target, 0.01);
      const accessor = doc.createAccessor().setType('SCALAR').setArray(new Uint32Array(reduced)).setBuffer(pos.getBuffer());
      prim.setIndices(accessor);
      compactPrimitive(prim);
    }
  };
}

// Smallest distance of any vertex from the model's Z axis in the XY plane: for the gate,
// the radius of the opening the event horizon fills.
function innerRadius(doc) {
  let best = Infinity;
  for (const node of doc.getRoot().listNodes()) {
    const mesh = node.getMesh();
    if (!mesh) continue;
    const m = node.getWorldMatrix();
    for (const prim of mesh.listPrimitives()) {
      const pos = prim.getAttribute('POSITION');
      const v = [0, 0, 0];
      for (let i = 0; i < pos.getCount(); i++) {
        pos.getElement(i, v);
        const x = m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12];
        const y = m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13];
        best = Math.min(best, Math.hypot(x, y));
      }
    }
  }
  return best;
}

// What the game needs to put things on the model: the height of its top surface over a
// grid (x along the length, z across), and its stern profile (for each slice across, the
// rearmost point and its height) where the engines are. Coordinates as in the game's ship
// frame, model centred and 1 unit long; empty cells are null.
const GRID = 24;
function shapeInfo(doc, dims) {
  const top = new Array(GRID * GRID).fill(null);
  const rear = new Array(GRID).fill(null);
  const [sx, , sz] = dims;
  const cell = (v, size) => Math.min(GRID - 1, Math.max(0, Math.floor((v / size + 0.5) * GRID)));
  for (const node of doc.getRoot().listNodes()) {
    const mesh = node.getMesh();
    if (!mesh) continue;
    const m = node.getWorldMatrix();
    for (const prim of mesh.listPrimitives()) {
      const pos = prim.getAttribute('POSITION');
      const v = [0, 0, 0];
      for (let i = 0; i < pos.getCount(); i++) {
        pos.getElement(i, v);
        const x = m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12];
        const y = m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13];
        const z = m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14];
        const k = cell(x, sx) * GRID + cell(z, sz);
        if (top[k] === null || y > top[k]) top[k] = y;
        const r = cell(z, sz);
        if (rear[r] === null || x < rear[r][0] - 1e-4) rear[r] = [x, y];
        else if (Math.abs(x - rear[r][0]) < 0.02) rear[r][1] = (rear[r][1] + y) / 2;
      }
    }
  }
  const round = (a) => a === null ? null : +a.toFixed(4);
  return { top: top.map(round), rear: rear.map(r => r === null ? null : r.map(round)) };
}

function triangles(doc) {
  let n = 0;
  for (const m of doc.getRoot().listMeshes()) for (const p of m.listPrimitives()) {
    const idx = p.getIndices();
    n += (idx ? idx.getCount() : p.getAttribute('POSITION').getCount()) / 3;
  }
  return Math.round(n);
}

const manifestPath = path.join(outDir, 'manifest.json');
const manifest = only.length && fs.existsSync(manifestPath) ? JSON.parse(fs.readFileSync(manifestPath, 'utf8')) : {};
for (const [name, cfg] of Object.entries(models)) {
  if (only.length && !only.includes(name)) continue;
  const full = path.join(source, name, 'scene.gltf');
  const file = cfg.file ? path.join(source, cfg.file) : fs.existsSync(full) ? full : path.join(source, `${name}.glb`);
  if (!fs.existsSync(file)) { console.log(`skip ${name}: ${file} missing`); continue; }
  const doc = await io.read(file);
  const root = doc.getRoot();
  const scene = root.getDefaultScene() || root.listScenes()[0];
  // The game doesn't play the models' animations, so drop them and their morph targets
  // (a morph-target mesh needs per-instance weights that copies of it wouldn't have).
  for (const a of root.listAnimations()) a.dispose();
  for (const mesh of root.listMeshes()) {
    mesh.setWeights([]);
    for (const prim of mesh.listPrimitives()) for (const t of prim.listTargets()) { prim.removeTarget(t); t.dispose(); }
  }

  // Specular-colour maps add little in the game, and their alpha channel would keep them as
  // huge PNGs.
  for (const ext of root.listExtensionsUsed()) if (ext.extensionName === 'KHR_materials_specular') ext.dispose();

  // Wrap everything in one node carrying the orientation, centring and scale.
  const wrapper = doc.createNode(`${name}_frame`);
  for (const child of scene.listChildren()) { scene.removeChild(child); wrapper.addChild(child); }
  scene.addChild(wrapper);
  wrapper.setRotation(basisQuat(cfg.forward, cfg.up || '+y'));
  const b = getBounds(scene);
  const size = b.max.map((v, i) => v - b.min[i]);
  const center = b.max.map((v, i) => (v + b.min[i]) / 2);
  const s = 1 / size[0];
  wrapper.setScale([s, s, s]);
  wrapper.setTranslation(center.map(c => -c * s));

  const before = triangles(doc);
  // Flat-shaded models store a normal and tangent per face, so no two triangles share a
  // vertex and nothing can be simplified. Drop them (keeping positions and texture
  // coordinates), weld, simplify, then rebuild flat normals; Bevy regenerates tangents.
  if (cfg.rebuild_normals) {
    for (const mesh of root.listMeshes()) for (const prim of mesh.listPrimitives()) {
      prim.setAttribute('NORMAL', null);
      prim.setAttribute('TANGENT', null);
    }
  }
  const ops = [dedup(), weld(), dedupTriangles()];
  // Models built from many small parts: merge the parts that share a material into one
  // mesh each (one draw call per material instead of one per part).
  if (cfg.join) ops.unshift(flatten(), join({ keepNamed: false }));
  if (cfg.triangles && before > cfg.triangles && cfg.sloppy) {
    // Meshes where every triangle has its own vertices (flat-shaded "triangle soup") can't
    // be simplified edge by edge; cluster vertices by position instead.
    ops.push(sloppySimplify(cfg.triangles / before));
  } else if (cfg.triangles && before > cfg.triangles) {
    ops.push(simplify({ simplifier: MeshoptSimplifier, ratio: cfg.triangles / before, error: cfg.error || 0.002 }));
  }
  if (cfg.rebuild_normals) ops.push(normals({ overwrite: true }));
  ops.push(dedupTriangles());
  // Textures: colour maps at most `texture` pixels square, the other maps (normal,
  // metal/roughness, emissive, occlusion) at most `detail`; stored as JPEG unless a
  // material needs alpha. The game builds the mipmaps when it loads them.
  const texSize = cfg.texture || 512;
  const detailSize = cfg.detail || texSize;
  const alpha = root.listMaterials().some(m => m.getAlphaMode() !== 'OPAQUE');
  const format = alpha ? undefined : 'jpeg';
  ops.push(
    textureCompress({ encoder: sharp, slots: /^baseColor/, resize: [texSize, texSize], targetFormat: format, quality: 90 }),
    textureCompress({ encoder: sharp, slots: /^(?!baseColor)/, resize: [detailSize, detailSize], targetFormat: 'jpeg', quality: 90 }),
    prune(),
  );
  await doc.transform(...ops);
  // Untextured models are painted by the game's hull shader, which works in the ship's own
  // frame: bake every node's transform into its mesh so mesh coordinates are ship
  // coordinates (bow at x = +0.5).
  if (cfg.bake) {
    await doc.transform(flatten());
    for (const node of root.listNodes()) if (node.getMesh()) clearNodeTransform(node);
    for (const node of root.listNodes()) if (!node.getMesh()) {
      node.setTranslation([0, 0, 0]).setRotation([0, 0, 0, 1]).setScale([1, 1, 1]);
    }
  }
  const after = getBounds(doc.getRoot().getDefaultScene() || doc.getRoot().listScenes()[0]);
  const out = path.join(outDir, `${name}.glb`);
  await io.write(out, doc);
  const dims = after.max.map((v, i) => v - after.min[i]);
  manifest[name] = {
    size: dims.map(v => +v.toFixed(4)),
    inner_radius: +innerRadius(doc).toFixed(4),
    ...shapeInfo(doc, dims),
    title: cfg.title, author: cfg.author, license: cfg.license,
    url: cfg.uid ? `https://sketchfab.com/3d-models/${cfg.uid}` : '',
  };
  console.log(`${name.padEnd(9)} ${before} -> ${triangles(doc)} triangles, ${dims.map(v => v.toFixed(3)).join(' x ')}, ${(fs.statSync(out).size / 1e6).toFixed(1)} MB`);
}

// Sizes, the gate's opening and the credits, read by the game (src/models.rs).
fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2) + '\n');
const credits = ['3D models from Sketchfab (https://sketchfab.com), used under their Creative Commons licenses,',
  'and the game\'s own models. They were rotated, rescaled, simplified and had their textures',
  'resized for the game.', '',
  ...Object.entries(manifest).map(([n, m]) => `${n}: "${m.title}" by ${m.author}, ${m.license}${m.url ? `\n    ${m.url}` : ''}`)];
fs.writeFileSync(path.join(outDir, 'CREDITS.txt'), credits.join('\n') + '\n');
