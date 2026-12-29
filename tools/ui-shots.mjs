// Pictures of every screen of the web game over a flat background, for checking the Rust UI. node ui-shots.mjs <web> <out>
import { openGame } from './browser.mjs'; import { writeFileSync, mkdirSync } from 'node:fs';
const [, , web, out] = process.argv; mkdirSync(out, { recursive: true }); const { page, close } = await openGame(web, { query: 'q=low&fixed' }); await page.evaluate(() => document.fonts.ready);
await page.addStyleTag({ content: '#game>canvas{visibility:hidden}.cw *,.cw *::before{transition:none!important;animation-play-state:paused!important}' }); const rects = {};
for (const [w, h] of [[1280, 720], [1920, 1080]]) {
  await page.setViewport({ width: w, height: h, deviceScaleFactor: 1 });
  for (const s of ['title', 'loading', 'ride', 'paused', 'win', 'line']) {
    await page.evaluate(async s => {
      __game.manual = true; const L = document.querySelector('.cw'), g = __game.G; const { createUI } = await import('./js/ui.js'); if (!window.__ui) { L.replaceChildren(); window.__ui = createUI(document.getElementById('game')); } const u = window.__ui;
      if (s === 'title') { u.showLoading(1, 'Ready'); u.showTitle(83.46); } if (s === 'loading') u.showLoading(.63, 'Hanging the decks'); if (s === 'ride' || s === 'line') { u.showTitle(0); u.hideTitle(); for (let i = 0; i < 60; i++) u.setHUD({ time: 83.46, speed: 4.23, lean: .43, limit: .86, checkpoint: 1 }); } if (s === 'paused') { u.showTitle(0); u.hideTitle(); u.showPause(true); } if (s === 'win') u.showWin({ time: 83.46, best: 71.2, falls: 3 }); document.querySelector('.cw-line').style.opacity = 0;
      if (s === 'line') { u.showWipeout('topple'); const l = document.querySelector('.cw-line'); l.classList.remove('show'); l.style.opacity = 1; }
    }, s);
    await page.evaluate(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))); await page.screenshot({ path: `${out}/${s}-${w}.png` });
    rects[`${s}-${w}`] = await page.evaluate(() => [...document.querySelectorAll('.cw-name span,.cw-goal span,.cw-play,.cw-best,.cw-hint.for-keys,.cw-hint.for-keys>span,.cw-hint kbd,.cw-load,.cw-load .l,.cw-load .track,.cw-pause h2,.cw-menu button,.cw-menu i,.cw-card,.cw-card h2,.cw-card .t,.cw-card dl>div,.cw-card dt,.cw-card dd,.cw-again,.cw-ico,.cw-inst,.cw-line')].map(e => { const r = e.getBoundingClientRect(), c = getComputedStyle(e); return [e.className || e.tagName, e.textContent.trim().slice(0, 24), r.x, r.y, r.width, r.height, c.fontSize].map(v => typeof v === 'number' ? +v.toFixed(2) : v); }).filter(r => r[4]));
  }
}
writeFileSync(`${out}/rects.json`, JSON.stringify(rects)); await close();
