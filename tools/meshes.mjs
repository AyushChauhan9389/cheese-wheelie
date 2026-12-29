// Dumps every mesh of the web game as the answer key for the Rust generators. node meshes.mjs <web> <out dir>
import { openGame } from './browser.mjs'; import { writeFileSync, mkdirSync } from 'node:fs'; import path from 'node:path';
const [, , web, out] = process.argv; mkdirSync(out, { recursive: true });
const { page, close } = await openGame(web, { post: async (n, b) => writeFileSync(path.join(out, path.basename(n)), b) });
console.log(await page.evaluate(async () => {
  const seen = new Set(), list = [], parts = []; let off = 0;
  const put = a => { const b = new Uint8Array(a.buffer, a.byteOffset, a.byteLength).slice(), r = { off, len: a.length, type: a.constructor.name }; parts.push(b); off += b.length; const pad = (4 - off % 4) % 4; if (pad) { parts.push(new Uint8Array(pad)); off += pad; } return r; };
  __game.scene.updateMatrixWorld(true); let n = 0;
  __game.scene.traverse(o => { if (!o.isMesh) return; const g = o.geometry, e = { name: o.name, i: n++, geo: g.id, mat: o.material.id, matrix: o.matrixWorld.toArray(), inst: o.isInstancedMesh ? [...o.instanceMatrix.array] : undefined, attrs: {} }; if (!seen.has(g.id)) { seen.add(g.id); for (const [k, a] of Object.entries(g.attributes)) e.attrs[k] = { ...put(a.array), size: a.itemSize }; if (g.index) e.index = put(g.index.array); } list.push(e); });
  const all = new Uint8Array(off); let p = 0; for (const b of parts) { all.set(b, p); p += b.length; }
  await fetch('/meshes.bin', { method: 'POST', body: all }); await fetch('/meshes.json', { method: 'POST', body: JSON.stringify(list) }); return `${list.length} meshes, ${off >> 20} MiB`;
}));
await close();
