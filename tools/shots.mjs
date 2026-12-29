// Saves pictures of the web game without its UI, plus the exact scene state behind each. node shots.mjs <web> <out> [quality]
import { openGame } from './browser.mjs'; import { writeFileSync, mkdirSync } from 'node:fs';
const [, , web, out, q = 'high'] = process.argv; mkdirSync(out, { recursive: true }); const { page, close } = await openGame(web, { query: `q=${q}&fixed` });
await page.addStyleTag({ content: '.cw{display:none!important}' }); await page.evaluate(() => { __game.manual = true; });
const spots = { title: null, start: [0, 0, 1.5, 0], steel: [0, .35, -18, 0], bend: [1.4, .5, -40.6, .9], discs: null, girder: null, gate: null };
const L = await page.evaluate(async () => { const l = await import('./js/level.js'); return { t: l.TURNTABLES, g: l.GIRDER_START, f: l.FINISH }; });
spots.discs = [L.t[0].x - 1.2, 1.2, L.t[0].z + 3.4, 0]; spots.girder = [L.g.x, 1.3, L.g.z - .4, L.g.heading]; spots.gate = [L.f.x, 1.9, L.f.z + 2.6, L.f.heading];
for (const [name, p] of Object.entries(spots)) {
  const s = await page.evaluate(async (p, name) => {
    const g = __game, r = g.ride; if (p) { r.reset({ x: p[0], y: p[1], z: p[2], heading: p[3] }); g.G.mode = 'ride'; g.G.started = false; g.rig.snap(r); g.rig.shot('chase', 60); } const raf = () => new Promise(requestAnimationFrame); for (let i = 0; i < 40; i++) { if (i > 37) { await raf(); await raf(); } if (p) { r.lean = 0; r.leanRate = 0; } g.frame(1 / 60); } // three.js redraws only once per browser frame
    const c = g.camera, sun = g.scene.children.find(o => o.isDirectionalLight), m = g.mouse, inv = m.object3D.matrixWorld.clone().invert(), M = inv.clone(), U = m.uniforms;
    return { t: r.t, pos: c.position.toArray(), world: c.matrixWorld.toArray(), fov: c.fov, sun: sun.position.toArray(), target: sun.target.position.toArray(), mouse: m.object3D.matrixWorld.toArray(), wheel: g.props.wheel.matrixWorld.toArray(), bones: m.skeleton.bones.map((b, j) => M.copy(inv).multiply(b.matrixWorld).multiply(m.skeleton.boneInverses[j]).toArray()), breath: U.breath.value, drag: U.drag.value.toArray(), blink: U.blink.value.x, whisk: U.whisk.value, whiskFwd: U.whiskFwd.value, focus: g.post.u.focus.value, range: g.post.u.range.value, bokeh: g.post.u.bokeh.value };
  }, p, name);
  await new Promise(r => setTimeout(r, 150)); await page.screenshot({ path: `${out}/${name}.png` }); writeFileSync(`${out}/${name}.json`, JSON.stringify(s));
}
await close();
