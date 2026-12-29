// Records the original mouse animation for core/tests/anim_parity.rs. node anim-trace.mjs <web>
import { openGame } from './browser.mjs'; import { writeFileSync } from 'node:fs';
const { page, close } = await openGame(process.argv[2], { query: 'q=low&fixed' });
const out = await page.evaluate(async () => {
  __game.manual = true; const THREE = await import('three/webgpu'), { createMouse } = await import('./js/mouse.js'); const m = await createMouse({ renderer: __game.renderer, quality: 'low' }), o = m.object3D, F = [], bm = new THREE.Matrix4();
  const modes = ['idle', 'ride', 'air', 'ride', 'fall', 'idle', 'win', 'ride']; let x = 0, z = 0, h = 0;
  for (let i = 0; i < 2400; i++) {
    const mode = modes[Math.floor(i / 300)], t = i / 60, dt = i % 97 === 5 ? .045 : 1 / 60, v = mode === 'ride' ? 6.5 * Math.sin(t * .8) : 0, lean = mode === 'ride' ? .8 * Math.sin(t * 1.7) : 0, panic = Math.max(0, Math.min(1, (Math.abs(lean) - .3) / .56)); h += lean * .02; x += Math.sin(h) * v * dt; z -= Math.cos(h) * v * dt; if (i === 1200) x += 5;
    o.position.set(x, 1.1 + (mode === 'air' ? Math.sin(t * 3) * .4 : 0), z); o.quaternion.setFromEuler(new THREE.Euler(mode === 'fall' ? t : 0, -h, -lean, 'YXZ')); o.updateMatrixWorld(true);
    const s = { mode, onWheel: mode !== 'fall', speed: v, surfaceVel: v, lean, leanRate: Math.cos(t * 1.7) * 1.3, steer: Math.sin(t * 2.1), vy: Math.cos(t * 3) * 4, panic, gearRadius: .55, lookAt: mode === 'idle' || mode === 'win' ? new THREE.Vector3(x + 1, 2, z - 2) : null };
    m.update(dt, s);
    const f = { dt, mode, v, lean, leanRate: s.leanRate, steer: s.steer, vy: s.vy, panic, look: s.lookAt?.toArray() ?? null, pos: o.position.toArray(), quat: o.quaternion.toArray() };
    if (i % 5 === 0 || i < 10) { o.updateMatrixWorld(true); const inv = o.matrixWorld.clone().invert(); f.bones = m.skeleton.bones.map((b, j) => bm.copy(inv).multiply(b.matrixWorld).multiply(m.skeleton.boneInverses[j]).toArray().filter((_, k) => k % 4 !== 3).map(v => +v.toFixed(9))); const U = m.uniforms; f.life = [U.breath.value, ...U.drag.value.toArray(), U.blink.value.x, U.whisk.value, U.whiskFwd.value]; }
    F.push(f);
  }
  return JSON.stringify(F);
});
writeFileSync(new URL('../core/tests/data/anim.json', import.meta.url), out); console.log((out.length / 1e6).toFixed(1), 'MB'); await close();
