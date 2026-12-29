// Injected before the game: names every WebGPU object and logs what a frame does with it.
(() => {
  const C = window.__cap = { objs: new Map(), next: 1, res: {}, log: null, writes: new Map() };
  const id = o => { if (!o) return null; if (!C.objs.has(o)) C.objs.set(o, C.next++); return C.objs.get(o); }; C.id = id;
  const ser = (v, d = 0) => { if (v === null || typeof v !== 'object') return typeof v === 'function' ? undefined : v; if (C.objs.has(v)) return { $: C.objs.get(v) }; if (ArrayBuffer.isView(v)) return { bytes: v.byteLength }; if (d > 9) return '…'; if (Array.isArray(v)) return v.map(x => ser(x, d + 1)); if (v[Symbol.iterator] && typeof v !== 'string') return [...v].map(x => ser(x, d + 1)); const p = Object.getPrototypeOf(v); if (p !== Object.prototype && p !== null && !/^(Object|GPU.*Descriptor|.*)$/.test(p.constructor.name)) return p.constructor.name; const o = {}; for (const k in v) o[k] = ser(v[k], d + 1); return o; };
  const D = GPUDevice.prototype;
  for (const n of ['createShaderModule', 'createRenderPipeline', 'createComputePipeline', 'createTexture', 'createSampler', 'createBindGroup', 'createBindGroupLayout', 'createPipelineLayout', 'createBuffer', 'createRenderBundleEncoder']) { const f = D[n]; D[n] = function (d) { C.device = this; if (n === 'createTexture') d.usage |= GPUTextureUsage.COPY_SRC; if (n === 'createBuffer' && !(d.usage & GPUBufferUsage.MAP_READ)) d.usage |= GPUBufferUsage.COPY_SRC; const o = f.call(this, d); C.res[id(o)] = { kind: n.slice(6), d: ser(d), obj: o }; return o; }; }
  for (const n of ['createRenderPipelineAsync', 'createComputePipelineAsync']) { const f = D[n]; D[n] = async function (d) { const s = ser(d), o = await f.call(this, d); C.res[id(o)] = { kind: n.slice(6, -5), d: s, obj: o }; return o; }; }
  const cv = GPUTexture.prototype.createView; GPUTexture.prototype.createView = function (d) { const o = cv.call(this, d); C.res[id(o)] = { kind: 'View', tex: id(this), d: ser(d) }; return o; };
  const log = (proto, names) => { for (const n of names) { const f = proto[n]; if (!f) continue; proto[n] = function (...a) { const r = f.apply(this, a); if (r && typeof r === 'object') id(r); if (C.log) C.log.push([n, id(this), ser(a), r && typeof r === 'object' ? id(r) : undefined]); return r; }; } };
  log(GPUCommandEncoder.prototype, ['beginRenderPass', 'beginComputePass', 'copyTextureToTexture', 'copyBufferToBuffer']);
  for (const p of [GPURenderPassEncoder.prototype, GPURenderBundleEncoder.prototype]) log(p, ['setPipeline', 'setBindGroup', 'setVertexBuffer', 'setIndexBuffer', 'draw', 'drawIndexed', 'setViewport', 'setScissorRect', 'executeBundles', 'finish', 'end']);
  log(GPUQueue.prototype, ['submit', 'writeBuffer', 'writeTexture']);
})();
