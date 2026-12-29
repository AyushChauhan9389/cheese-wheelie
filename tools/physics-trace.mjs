// Records rides through the original js/physics.js; tests/physics_parity.rs replays them through the Rust port.
// Usage: node physics-trace.mjs <path to the web game>
import { writeFileSync, readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import path from 'node:path';
const web = path.resolve(process.argv[2]);
// the web game has no package.json, so load its modules as data to get ES module semantics
const url = src => 'data:text/javascript;base64,' + Buffer.from(src).toString('base64');
const level = url(readFileSync(path.join(web, 'js/level.js'), 'utf8'));
const L = await import(level);
const { Ride } = await import(url(readFileSync(path.join(web, 'js/physics.js'), 'utf8').replace("'./level.js'", `'${level}'`)));
const obstacles = JSON.parse(readFileSync(path.join(web, 'assets/obstacles.json'), 'utf8')); for (const o of obstacles) o.yaw = 2 * Math.atan2(o.quat[1], o.quat[3]);
const out = []; let s = 12345; const rnd = () => (s = (s * 48271) % 2147483647) / 2147483647;
const seen = {};
for (let run = 0; run < 240; run++) {
  const r = new Ride(obstacles), cp = run % L.CHECKPOINTS.length; r.reset(L.CHECKPOINTS[cp]);
  const steps = []; let lean = 0, th = 1, hold = 0;
  for (let i = 0; i < 1800 && !r.crash && !r.done; i++) {
    if (hold-- <= 0) { hold = 10 + rnd() * 60 | 0; lean = rnd() < .5 ? 0 : rnd() * 2 - 1; th = rnd() < .8 ? 1 : rnd() * 2 - 1; }
    // most runs steer back upright so that they get far enough to meet things
    const u = run % 4 ? Math.max(-1, Math.min(1, lean * .25 - r.lean * 2 - r.leanRate * .3)) : lean, jump = rnd() < .012;
    r.step(1 / 120, { lean: u, throttle: th, jump });
    steps.push([u, th, jump ? 1 : 0, r.x, r.y, r.z, r.heading, r.v, r.vy, r.lean, r.leanRate, r.roll]);
  }
  const ev = r.events.filter(e => e.type !== 'surface').map(e => e.type + (e.reason ? ':' + e.reason : '')); for (const e of ev) seen[e] = (seen[e] || 0) + 1;
  out.push({ cp, steps, events: ev });
}
writeFileSync(new URL('../core/tests/data/physics.json', import.meta.url), JSON.stringify(out));
console.log(out.reduce((a, r) => a + r.steps.length, 0), 'steps', seen);
