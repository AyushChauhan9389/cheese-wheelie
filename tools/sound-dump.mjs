// Writes the web game's synthesised sounds for core/tests/sound_parity.rs. node sound-dump.mjs <web> <out>
import { openGame } from './browser.mjs'; import { writeFileSync } from 'node:fs'; import path from 'node:path';
const [, , web, out] = process.argv; const { page, close } = await openGame(web, { query: 'q=low&fixed', post: async (n, b) => writeFileSync(path.join(out, path.basename(n)), b) });
await page.evaluate(async () => { await __game.audio.ready; const B = __game.audio._bank(), idx = {}, parts = []; let n = 0; for (const [k, v] of Object.entries(B)) idx[k] = v.flat().map(a => { const r = [n, a.length]; parts.push(a); n += a.length; return r; }); const all = new Float32Array(n); let o = 0; for (const p of parts) { all.set(p, o); o += p.length; } await fetch('/sound.bin', { method: 'POST', body: all }); await fetch('/sound.json', { method: 'POST', body: JSON.stringify(idx) }); });
await close();
