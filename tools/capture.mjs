// Records one frame of the web game. node capture.mjs <web> <out dir> [quality]
import { openGame } from './browser.mjs'; import { writeFileSync, mkdirSync, readFileSync } from 'node:fs'; import path from 'node:path';
const [, , web, out, q = 'high'] = process.argv; mkdirSync(out + '/tex', { recursive: true });
const { page, close } = await openGame(web, { query: `q=${q}&fixed`, inject: readFileSync('hook.js', 'utf8'), post: async (n, b) => { writeFileSync(path.join(out, path.basename(path.dirname(n)) === 'tex' ? 'tex/' + path.basename(n) : path.basename(n)), b); } });
await page.evaluate(async () => {
  const C = __cap, g = __game; g.manual = true; await new Promise(r => setTimeout(r, 300)); g.frame(1 / 60); C.log = []; g.frame(1 / 60); const log = C.log; C.log = null; await C.device.queue.onSubmittedWorkDone();
  const send = (n, b) => fetch('/' + n, { method: 'POST', body: b });
  const used = new Set(), walk = i => { if (!i || used.has(i)) return; used.add(i); const r = C.res[i]; if (!r) return; if (r.tex) walk(r.tex); JSON.stringify(r.d, (k, v) => { if (v && v.$) walk(v.$); return v; }); };
  JSON.stringify(log, (k, v) => { if (v && v.$) walk(v.$); return v; });
  const res = {}; for (const i of used) { const r = C.res[i]; if (r) res[i] = { kind: r.kind, tex: r.tex, d: r.d }; }
  // contents of the small buffers in use (uniforms)
  const D = C.device, bufs = {}; for (const i of used) { const r = C.res[i]; if (r?.kind !== 'Buffer' || r.d.size > 20000) continue; const rb = D.createBuffer({ size: r.d.size, usage: 9 }), e = D.createCommandEncoder(); e.copyBufferToBuffer(r.obj, 0, rb, 0, r.d.size); D.queue.submit([e.finish()]); await rb.mapAsync(1); bufs[i] = [...new Uint32Array(rb.getMappedRange())]; rb.destroy(); }
  await send('frame.json', JSON.stringify({ log, res, bufs, cam: { p: g.camera.position.toArray(), proj: g.camera.projectionMatrix.elements, view: g.camera.matrixWorldInverse.elements, world: g.camera.matrixWorld.elements }, shadow: g.scene.children.find(o => o.isDirectionalLight).shadow.matrix.elements }));
});
await close();
