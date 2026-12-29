// Opens the web game in headless Chrome. Shared by the export and reference-screenshot tools.
import http from 'node:http'; import { readFile } from 'node:fs/promises'; import path from 'node:path'; import puppeteer from 'puppeteer-core';
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.webp': 'image/webp', '.jpg': 'image/jpeg' };
export async function openGame(web, { w = 1280, h = 720, query = 'q=high&fixed', post, inject } = {}) {
  web = path.resolve(web);
  const server = http.createServer(async (q, r) => {
    const u = new URL(q.url, 'http://x');
    if (q.method === 'POST') { const c = []; for await (const d of q) c.push(d); await post(decodeURIComponent(u.pathname.slice(1)), Buffer.concat(c)); return r.end('ok'); }
    const f = path.join(web, u.pathname === '/' ? 'index.html' : decodeURIComponent(u.pathname));
    if (!f.startsWith(web + path.sep)) { r.writeHead(403); return r.end(); }
    try { const b = await readFile(f); r.writeHead(200, { 'content-type': TYPES[path.extname(f)] || 'application/octet-stream' }); r.end(b); } catch { r.writeHead(404); r.end(); }
  }).listen(0, '127.0.0.1'); await new Promise(r => server.once('listening', r));
  const browser = await puppeteer.launch({ executablePath: process.env.CHROME || 'C:/Program Files/Google/Chrome/Application/chrome.exe', headless: true, protocolTimeout: 600000, args: ['--enable-unsafe-webgpu', '--force_high_performance_gpu', '--autoplay-policy=no-user-gesture-required', `--window-size=${w},${h}`] });
  const page = await browser.newPage(); await page.setViewport({ width: w, height: h, deviceScaleFactor: 1 });
  if (inject) await page.evaluateOnNewDocument(inject);
  page.on('console', m => { if (['error', 'warn'].includes(m.type())) console.log('[page]', m.text().slice(0, 300)); }); page.on('pageerror', e => console.log('[page error]', e.message));
  await page.goto(`http://127.0.0.1:${server.address().port}/?${query}`);
  await page.waitForFunction('window.__ready === true', { timeout: 180000 });
  return { page, close: async () => { await browser.close(); server.close(); } };
}
