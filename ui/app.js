// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
import { api, bytes, openPage } from './api.js';
import { View, STOPS, IRE } from './gl.js';
import { builtin, parseCube } from './lut.js';
import { drawScope } from './scopes.js';
import { LANGS, lang, setLang, t, translatePage } from './i18n.js';

const $ = s => document.querySelector(s), $$ = s => [...document.querySelectorAll(s)];
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e; };

// ---------- State ----------
const prefs = Object.assign({ mode: 'monitor', active: 0, input: 'vlog', lut: 'builtin', false: false, zebra: false, zebraAt: 75, peak: false, peakAt: 55, guide: '', scope: 'wave', post: true }, load());
function load() { try { return JSON.parse(localStorage.getItem('delas_monitor')) ?? {}; } catch { return {}; } }
if (prefs.mode === 'regie') prefs.mode = 'multiview'; // name before version 0.3
function save() { try { localStorage.setItem('delas_monitor', JSON.stringify(prefs)); } catch { /* works without storage */ } }
let status = { cams: [], takes: [], events: [] }, tiles = new Map(), lutData = null, zoomed = false, busyRec = false, panel = null, camsSig = '', logSig = '';

function toast(text, bad) {
  const e = el('div', 'toast' + (bad ? ' bad' : ''), String(text));
  $('#toasts').append(e); setTimeout(() => e.remove(), bad ? 7000 : 3200);
}
const run = async (f, ok) => { try { const r = await f(); if (ok) toast(ok); return r; } catch (e) { toast(e?.message ?? e, true); } };

// ---------- LUTs ----------
async function listLuts() {
  const names = await run(() => api('luts')) ?? [];
  const s = $('#lut'); s.replaceChildren();
  for (const [v, name] of [['', t('Off')], ['builtin', 'V-Log → 709'], ...names.map(n => ['f:' + n, n.replace(/\.cube$/i, '')]), ['+', t('Load LUT …')]]) s.add(new Option(name, v));
  if (![...s.options].some(o => o.value === prefs.lut)) prefs.lut = 'builtin';
  s.value = prefs.lut;
}
async function useLut(v) {
  try {
    lutData = !v ? null : v === 'builtin' ? builtin() : parseCube(new TextDecoder().decode(await bytes('lut_get', { name: v.slice(2) })));
    prefs.lut = v;
  } catch (e) { toast(e, true); lutData = builtin(); prefs.lut = 'builtin'; }
  $('#lut').value = prefs.lut; save();
}
$('#lut').onchange = e => { if (e.target.value === '+') { e.target.value = prefs.lut; $('#cube').click(); } else useLut(e.target.value); };
$('#cube').onchange = async e => {
  let last;
  for (const f of e.target.files) await run(async () => {
    const text = await f.text(); parseCube(text);
    const name = f.name.replace(/[/\\:]/g, '-').replace(/^\.+/, '');
    await api('lut_save', { name, text }); last = name;
  });
  e.target.value = '';
  await listLuts(); if (last) { await useLut('f:' + last); toast(t('LUT loaded')); }
};

// ---------- Tiles ----------
const KEYS = [['iso', 'ISO'], ['shutter', t('Shutter')], ['iris', t('Iris')], ['wb', t('White balance')]];

class Tile {
  constructor(id) {
    this.id = id; this.seq = 0; this.alive = true; this.zoom = [1, .5, .5];
    const r = this.root = el('article', 'tile');
    r.innerHTML = `<div class="head"><i class="dot"></i><span class="name"></span><span class="tc"></span><span class="meta"></span><button class="recbtn">REC</button></div>
      <div class="view"><div class="frame"><canvas class="gl"></canvas><div class="guides"></div><div class="legend"></div><canvas class="scope"></canvas></div><div class="msg" hidden><p></p><button class="btn"></button></div></div><div class="exp"></div>`;
    this.$ = s => r.querySelector(s);
    this.view = new View(this.$('canvas.gl'));
    this.$('.recbtn').onclick = () => record([this.id], !this.cam?.rec);
    this.$('canvas.gl').onclick = e => this.click(e);
    this.$('.name').ondblclick = () => { prefs.active = this.id; setMode('monitor'); };
    this.fields = {};
    for (const [k, name] of KEYS) {
      const l = el('label', '', name), s = el('select'), o = el('output');
      s.onchange = () => { const v = s.value; s.disabled = true; run(() => api('set', { id: this.id, key: k, value: v })).then(() => { s.disabled = false; s.blur(); poll(); }); };
      l.append(s, o); this.$('.exp').append(l); this.fields[k] = { l, s, o, sig: '' };
    }
    this.resize = new ResizeObserver(() => this.fit()); this.resize.observe(this.$('.view'));
    this.loop();
  }
  fit() {
    const v = this.$('.view'), f = this.$('.frame'), a = (this.view.w / this.view.h) || 16 / 9;
    const w = Math.min(v.clientWidth, v.clientHeight * a);
    f.style.width = Math.floor(w) + 'px'; f.style.height = Math.floor(w / a) + 'px';
  }
  async loop() {
    while (this.alive) {
      try {
        const b = await bytes('frame', { id: this.id, after: this.seq });
        if (!this.alive) break;
        if (b.byteLength < 17) { if (this.cam?.status !== 'ready') await new Promise(r => setTimeout(r, 250)); continue; }
        const last = this.seq; this.seq = Number(new DataView(b).getBigUint64(0, true));
        const bmp = await createImageBitmap(new Blob([new Uint8Array(b, 16)], { type: 'image/jpeg' }));
        const resized = bmp.width !== this.view.w || bmp.height !== this.view.h;
        this.view.setFrame(bmp); bmp.close(); this.fresh = true;
        if (this.pull) { const p = this.pull, n = performance.now(); if (p.t) p.gap = Math.max(p.gap, n - p.t); p.t = n; p.skipped += Math.max(0, this.seq - last - 1); }
        if (resized) { this.fit(); guides(); }
      } catch { await new Promise(r => setTimeout(r, 300)); }
    }
  }
  click(e) {
    const r = e.currentTarget.getBoundingClientRect(), x = (e.clientX - r.left) / r.width, y = (e.clientY - r.top) / r.height;
    if (zoomed) { const h = .5 / this.zoom[0]; this.zoom = [this.zoom[0], ...[[x, 1], [y, 2]].map(([v, i]) => Math.min(1 - h, Math.max(h, this.zoom[i] + (v - .5) / this.zoom[0])))]; return; }
    const b = el('div', 'afbox'); b.style.left = x * 100 + '%'; b.style.top = y * 100 + '%'; this.$('.frame').append(b); setTimeout(() => b.remove(), 950);
    const p = this.pull = { t: 0, gap: 0, skipped: 0 };
    setTimeout(() => { if (this.pull !== p) return; this.pull = null; api('afreport', { id: this.id, gap: p.gap, skipped: p.skipped }).catch(() => {}); }, 3200);
    run(() => api('af', { id: this.id, x, y, once: e.shiftKey }));
  }
  draw(s, scopeDue) {
    this.view.setLut(lutData);
    const z = zoomed ? this.zoom : [1, .5, .5];
    if (this.fresh || s.zebra || z[0] !== this.lastZoom || s.sig !== this.lastSig) { this.view.draw(s, z); this.lastSig = s.sig; this.lastZoom = z[0]; }
    if (scopeDue && prefs.scope) { const p = this.view.measure(s); if (p) drawScope(this.$('.scope'), prefs.scope, p); this.view.draw(s, z); }
    this.fresh = false;
  }
  update(c, differs) {
    this.cam = c;
    this.root.classList.toggle('rec', c.rec);
    this.$('.dot').className = 'dot ' + c.status;
    this.$('.name').textContent = c.name || c.address;
    this.$('.tc').textContent = c.rec ? '● ' + clock((status.now - c.recSince) / 1000) : '';
    const batt = c.battery && t('Battery {level}', { level: c.battery });
    this.$('.meta').textContent = [c.status === 'ready' && (c.format ? [c.format.fps, c.format.res, c.format.file].filter(Boolean).join(' ') : t('Preview {fps} fps', { fps: c.fps.toLocaleString(lang) })), batt, c.remain != null && t('{time} left', { time: left(c.remain) })].filter(Boolean).join('  ·  ');
    this.$('.recbtn').textContent = c.rec ? t('Stop') : 'REC';
    const m = this.$('.msg'), b = m.querySelector('button'), show = c.status !== 'ready' && !(c.status === 'silent' && c.rec);
    m.hidden = !show; m.querySelector('p').textContent = c.message;
    b.hidden = !['error', 'locked', 'off'].includes(c.status);
    b.textContent = c.status === 'locked' ? t('Checked, release') : t('Reconnect');
    b.onclick = () => run(() => api(c.status === 'locked' ? 'unlock' : 'reconnect', { id: c.id })).then(poll);
    for (const [k] of KEYS) {
      const f = this.fields[k], v = c.settings[k];
      f.l.hidden = !v; if (!v) continue;
      const lock = k === 'shutter', ro = lock || !v.options.length; f.s.hidden = ro; f.o.hidden = !ro; f.o.textContent = named(v.label);
      f.l.title = lock ? t('Locked on purpose, only adjustable on the camera') : ro ? t('Only adjustable on this camera itself') : '';
      f.l.classList.toggle('differs', differs.has(k));
      if (document.activeElement === f.s || f.s.disabled) continue;
      const sig = JSON.stringify(v);
      if (sig === f.sig) continue;
      f.sig = sig; f.s.replaceChildren(...v.options.map(([a, name]) => new Option(named(name), a)));
      if (!v.options.some(o => o[0] === v.value)) f.s.prepend(new Option(named(v.label), v.value));
      f.s.value = v.value;
    }
  }
  remove() { this.alive = false; this.resize.disconnect(); this.view.gl.getExtension('WEBGL_lose_context')?.loseContext(); this.root.remove(); }
}

/** Camera values come in English, e.g. "Daylight" or "White 2". */
const named = v => { const m = /^White (\d)$/.exec(v); return m ? t('White {number}', { number: m[1] }) : t(v); };
const pad = n => String(Math.floor(n)).padStart(2, '0');
const clock = s => { s = Math.max(0, s); return (s >= 3600 ? Math.floor(s / 3600) + ':' : '') + pad(s / 60 % 60) + ':' + pad(s % 60); };
const left = s => s >= 3600 ? `${Math.floor(s / 3600)} h ${pad(s / 60 % 60)}` : `${Math.floor(s / 60)} min`;
const time = t => new Date(t).toLocaleTimeString(lang);

// ---------- Recording ----------
async function record(ids, on) {
  if (busyRec || !ids.length) return;
  busyRec = true; renderRec();
  const r = await run(() => api('rec', { ids, on }));
  busyRec = false;
  if (r) {
    const bad = r.cams.filter(c => !c.ok);
    bad.forEach(c => toast(`${c.name}: ${c.message}`, true));
    const good = r.cams.length - bad.length;
    if (good) toast((good === 1 ? t(on ? '{name} is recording' : '{name} stopped', { name: r.cams.find(c => c.ok).name }) : t(on ? '{count} cameras are recording' : '{count} cameras stopped', { count: good }))
      + (on && r.spreadMs != null ? t(', acknowledged within {ms} ms', { ms: r.spreadMs }) : ''));
  }
  poll();
}
const shown = () => prefs.mode === 'multiview' ? status.cams : status.cams.filter(c => c.id === prefs.active);
function recTargets() {
  const c = shown(), rec = c.filter(x => x.rec);
  return rec.length ? [rec, false] : [c.filter(x => x.status === 'ready'), true];
}
function renderRec() {
  const [c, on] = recTargets(), b = $('#rec');
  b.disabled = busyRec || !c.length; b.classList.toggle('on', !on);
  const all = prefs.mode === 'multiview' && c.length > 1;
  b.querySelector('span').textContent = busyRec ? t('One moment …') : on ? (all ? t('REC all {count}', { count: c.length }) : 'REC') : (all ? t('Stop all {count}', { count: c.length }) : t('Stop'));
}
$('#rec').onclick = () => { const [c, on] = recTargets(); record(c.map(x => x.id), on); };

// ---------- Comparison between cameras ----------
function compare() {
  const c = status.cams.filter(x => x.status === 'ready'), out = [], keys = new Set();
  const rec = c.filter(x => x.rec).length;
  if (rec && rec < c.length) { const n = c.filter(x => !x.rec).map(x => x.name); out.push(t('Not recording: {names}', { names: n.join(', ') })); }
  if (c.length > 1) for (const [k, name] of KEYS.filter(k => k[0] === 'shutter' || k[0] === 'wb')) {
    const v = new Set(c.map(x => x.settings[k]?.label).filter(Boolean));
    if (v.size > 1) { keys.add(k); out.push(t('{name} differs', { name })); }
  }
  // Recording format: name which camera is set to what, per property.
  let hard = false;
  if (c.length > 1) for (const [k, name] of [['fps', t('Frame rate')], ['res', t('Resolution')], ['file', t('File format')]]) {
    const by = new Map();
    for (const x of c) { const v = x.format?.[k]; if (v) by.set(v, [...(by.get(v) ?? []), x.name.replace(/^DC-/, '')]); }
    const lost = k === 'fps' ? c.filter(x => x.format && !x.format.fps) : [];
    lost.forEach(x => out.push(t('{name}: recording format not readable, please check on the camera', { name: x.name.replace(/^DC-/, '') })));
    if (by.size > 1) { hard = true; out.unshift(`${name}: ` + [...by].map(([v, n]) => `${n.join(' + ')} ${v}`).join(', ')); }
  }
  $('#guard').classList.toggle('hard', hard); $('#rec').classList.toggle('warn', hard && !rec);
  for (const x of status.cams) {
    if (x.status === 'silent' && x.rec) out.push(t('{name}: radio gap, recording goes on', { name: x.name }));
    if (x.remain != null && x.remain < 600) out.push(t('{name}: only {time} of storage left', { name: x.name, time: left(x.remain) }));
    if (/^[01]\/|^([0-9]|1\d) %/.test(x.battery)) out.push(t('{name}: battery almost empty', { name: x.name }));
  }
  $('#guard').title = out.join('\n');
  $('#guard').textContent = out.length ? '⚠ ' + out.join('  ·  ') : '';
  return keys;
}

// ---------- Rendering ----------
function render() {
  const cams = status.cams;
  if (cams.length && !cams.some(c => c.id === prefs.active)) prefs.active = cams[0].id;
  const vis = shown().slice(0, 4), ids = new Set(vis.map(c => c.id));
  for (const [id, x] of tiles) if (!ids.has(id)) { x.remove(); tiles.delete(id); }
  const differs = compare();
  for (const c of vis) {
    let x = tiles.get(c.id);
    if (!x) { try { x = new Tile(c.id); } catch (e) { toast(e, true); continue; } tiles.set(c.id, x); $('#stage').append(x.root); guides(); }
    x.update(c, differs);
  }
  $('#empty').hidden = cams.length > 0;
  $('#stage').className = 'n' + (vis.length <= 1 ? 1 : vis.length === 2 ? 2 : 4);
  $$('#mode button').forEach(b => b.setAttribute('aria-selected', b.dataset.mode === prefs.mode));
  renderRec(); renderPanel();
}
function renderPanel() {
  $('#panel').hidden = !panel; $('#p-cams').hidden = panel !== 'cams'; $('#p-log').hidden = panel !== 'log'; $('#p-about').hidden = panel !== 'about';
  $('#btn-cams').setAttribute('aria-pressed', panel === 'cams'); $('#btn-log').setAttribute('aria-pressed', panel === 'log');
  $('#version').textContent = status.version ? t('Version {version}', { version: status.version }) : '';
  if (panel === 'cams') {
    const sig = JSON.stringify(status.cams.map(c => [c.id, c.name, c.status, c.message, c.gaps, c.longestGap, Math.round(c.fps), c.id === prefs.active, c.rec]));
    if (sig === camsSig) return; camsSig = sig;
    $('#cam-list').replaceChildren(...(status.cams.length ? status.cams.map(c => {
      const d = el('div', 'item'), l = el('div', 'l'), r = el('div', 'row');
      l.append(el('i', 'dot ' + c.status), el('b', '', c.name || c.address));
      const s = el('button', 'btn small', t('Show')), x = el('button', 'btn small', t('Disconnect'));
      s.onclick = () => { prefs.active = c.id; setMode('monitor'); };
      x.onclick = () => run(() => api('disconnect', { id: c.id })).then(poll); x.disabled = c.rec;
      r.append(s, x);
      d.append(l, el('small', '', [{ usb: 'USB', wifi: t('Wi-Fi {address}', { address: c.address }), sim: 'Simulator' }[c.kind], c.model !== c.name && c.model, c.firmware && 'Firmware ' + c.firmware].filter(Boolean).join(' · ')),
        el('small', '', c.status === 'ready' ? (c.gaps ? t('{count} dropouts, longest {ms} ms', { count: c.gaps, ms: c.longestGap }) : t('No dropouts')) + ', ' + t('Preview {fps} fps', { fps: Math.round(c.fps) }) : c.message), r);
      return d;
    }) : [el('p', 'muted', t('None yet. USB cameras appear on their own.'))]));
  }
  if (panel === 'log') {
    const sig = JSON.stringify([status.takes, status.events]); if (sig === logSig) return; logSig = sig;
    const by = new Map(); status.takes.forEach(x => by.set(x.no, [...(by.get(x.no) ?? []), x]));
    $('#takes').replaceChildren(...(by.size ? [...by].map(([no, l]) => {
      const a = l.filter(x => x.acked), min = Math.min(...a.map(x => x.acked)), d = el('div', 'item');
      d.append(el('b', '', `Take ${no}  ·  ${time(l[0].sent)}`), ...l.map(x => el('small', '', `${x.name}: ` + (x.ok ? (l.length > 1 ? `+${Math.round(x.acked - min)} ms, ` : '') + (x.stop ? clock((x.stop - x.sent) / 1000) : t('running')) : x.note))));
      return d;
    }) : [el('p', 'muted', t('No recording yet.'))]));
    $('#events').replaceChildren(...status.events.map(e => { const d = el('div', 'ev ' + e.kind); d.append(el('time', '', time(e.t)), el('span', '', (e.cam ? e.cam + ': ' : '') + e.text)); return d; }));
  }
}
function guides() {
  for (const x of tiles.values()) {
    const g = x.$('.guides'), v = prefs.guide; g.replaceChildren();
    const box = (tag, l, tp, w, h) => { const e = el(tag); Object.assign(e.style, { left: l + '%', top: tp + '%', width: typeof w === 'string' ? w : w + '%', height: typeof h === 'string' ? h : h + '%' }); g.append(e); };
    if (v === 'thirds') for (const p of [100 / 3, 200 / 3]) { box('span', p, 0, '1px', 100); box('span', 0, p, 100, '1px'); }
    else if (v) {
      const a = (x.view.w / x.view.h) || 16 / 9, r = +v;
      if (r > a) { const h = a / r * 100, o = (100 - h) / 2; box('em', 0, 0, 100, o); box('em', 0, 100 - o, 100, o); box('b', 0, o, 100, h); }
      else { const w = r / a * 100, o = (100 - w) / 2; box('em', 0, 0, o, 100); box('em', 100 - o, 0, o, 100); box('b', o, 0, w, 100); }
    }
  }
}
function legend() {
  for (const x of tiles.values()) {
    const key = prefs.false ? prefs.input : ''; if (x.leg === key) continue; x.leg = key;
    x.$('.legend').replaceChildren(...(prefs.false ? (prefs.input === 'vlog' ? STOPS : IRE) : []).map(([n, c], i) => { const s = el('span', '', n); s.style.background = c; if (prefs.input === 'vlog' ? i < 4 : i < 2 || i === 5) s.style.color = '#fff'; return s; }));
  }
}

// ---------- Controls ----------
function setMode(m) { prefs.mode = m; save(); render(); syncTools(); }
$$('#mode button').forEach(b => b.onclick = () => setMode(b.dataset.mode));
function syncTools() {
  $$('[data-tool]').forEach(b => b.setAttribute('aria-pressed', b.dataset.tool === 'zoom' ? zoomed : !!prefs[b.dataset.tool]));
  $('#zebra-level').value = prefs.zebraAt; $('#zebra-out').textContent = prefs.zebraAt + ' %'; $('#peak-level').value = prefs.peakAt;
  $('#input').value = prefs.input; $('#guide').value = prefs.guide; $('#scope').value = prefs.scope;
  $('[data-tool=post]').hidden = !prefs.scope || !prefs.lut;
  for (const x of tiles.values()) x.$('.scope').hidden = !prefs.scope;
  legend();
}
function toggle(tool) { if (tool === 'zoom') { zoomed = !zoomed; tiles.forEach(x => x.zoom = [3, .5, .5]); } else prefs[tool] = !prefs[tool]; save(); syncTools(); }
$$('[data-tool]').forEach(b => b.onclick = () => toggle(b.dataset.tool));
for (const [s, k] of [['#input', 'input'], ['#guide', 'guide'], ['#scope', 'scope']]) $(s).onchange = e => { prefs[k] = e.target.value; e.target.blur(); save(); syncTools(); guides(); };
$('#zebra-level').oninput = e => { prefs.zebraAt = +e.target.value; save(); syncTools(); };
$('#peak-level').oninput = e => { prefs.peakAt = +e.target.value; save(); };
const show = p => { panel = panel === p ? null : p; camsSig = logSig = ''; render(); };
$('#btn-cams').onclick = () => show('cams'); $('#btn-log').onclick = () => show('log'); $('#btn-about').onclick = () => show('about'); $('#panel-close').onclick = () => show(panel);
$('#homepage').onclick = () => run(async () => openPage('home')); $('#source').onclick = () => run(async () => openPage('source'));
$('#lang').append(...Object.entries(LANGS).map(([k, v]) => new Option(v, k))); $('#lang').value = lang; $('#lang').onchange = e => setLang(e.target.value);

async function search() {
  panel = 'cams'; render();
  $$('[data-act=search]').forEach(b => { b.disabled = true; }); $('#found').replaceChildren(el('p', 'muted', t('Searching …')));
  const l = await run(() => api('discover')) ?? [];
  $$('[data-act=search]').forEach(b => { b.disabled = false; });
  $('#found').replaceChildren(...(l.length ? l.map(c => {
    const d = el('div', 'item'), b = el('button', 'btn small', t('Connect')), l = el('div', 'l'); l.append(el('b', '', c.name || c.model));
    b.onclick = () => run(() => api('connect', { address: c.address }), t('Connecting')).then(poll);
    d.append(l, el('small', '', `${c.model} · ${c.address}`), b); return d;
  }) : [el('p', 'muted', t('No Lumix found. Is the camera waiting in "Remote Shooting" and in the same Wi-Fi as this device? If the system asks for access to the local network, please allow it and search again.'))]));
}
document.addEventListener('click', e => {
  const a = e.target.closest('[data-act]')?.dataset.act;
  if (a === 'search') search();
  if (a === 'sim' || a === 'sim4') { prefs.mode = 'multiview'; run(() => api('sim', { count: a === 'sim' ? 3 : 4 })).then(poll); }
});
$('#add').onsubmit = e => { e.preventDefault(); const address = $('#ip').value.trim(); if (address) run(() => api('connect', { address }), t('Connecting')).then(r => { if (r) $('#ip').value = ''; poll(); }); };
$('#mark').onsubmit = e => { e.preventDefault(); run(() => api('mark', { text: $('#mark-text').value }), t('Marker set')).then(poll); $('#mark-text').value = ''; };
$('#tcscan').onclick = async e => { e.target.disabled = true; await run(() => api('scan', { id: prefs.active }), t('Search finished, the result is in the log')); e.target.disabled = false; };
$('#export').onclick = async () => { const r = await run(() => api('export')); if (r) { toast(t('Saved: {path}', { path: r.path })); api('reveal', { path: r.path }).catch(() => {}); } };

document.addEventListener('keydown', e => {
  if (e.metaKey || e.ctrlKey || e.altKey || e.target.matches('input:not([type=range]),select')) return;
  const k = e.key.toLowerCase();
  if (k === 'r') { const [c, on] = recTargets(); if (on && !e.shiftKey) record(c.map(x => x.id), true); else if (!on && e.shiftKey) record(c.map(x => x.id), false); else if (!on) toast(t('Shift + R to stop')); }
  else if ('1234'.includes(k) && status.cams[k - 1]) { prefs.active = status.cams[k - 1].id; setMode('monitor'); }
  else if (k === 'g') setMode('multiview');
  else if (k === 'm') run(() => api('mark', { text: '' }), t('Marker set')).then(poll);
  else if (k === 'l') useLut(prefs.lut ? '' : 'builtin').then(syncTools);
  else if ({ f: 1, z: 1, p: 1, x: 1 }[k]) toggle({ f: 'false', z: 'zebra', p: 'peak', x: 'zoom' }[k]);
});

let polling = false;
// A click is lost if the text under the pointer is replaced between press and release (WebKit).
// So nothing is redrawn while a button is held, for 3 s at most.
let pressed = 0;
addEventListener('pointerdown', () => { pressed = performance.now(); }, true);
for (const e of ['pointerup', 'pointercancel']) addEventListener(e, () => setTimeout(() => { pressed = 0; }), true);
const held = () => pressed && performance.now() - pressed < 3000;
async function poll() { if (polling) return; polling = true; try { status = await api('status'); if (!held()) { render(); syncTools(); } } catch (e) { console.error(e); } polling = false; }
let lastScope = 0;
function frame(t) {
  const due = t - lastScope > 90; if (due) lastScope = t;
  const s = { lut: !!lutData, log: prefs.input === 'vlog', false: prefs.false, zebra: prefs.zebra, zebraAt: prefs.zebraAt / 100, peak: prefs.peak, peakAt: .9 - prefs.peakAt / 100 * .82, post: prefs.post };
  s.sig = JSON.stringify(s) + prefs.lut + innerWidth + innerHeight + panel;
  for (const x of tiles.values()) x.draw(s, due);
  requestAnimationFrame(frame);
}
// Keep the screen on while a camera is connected. The system drops the lock whenever the app is hidden.
let awake = null;
async function stayAwake() {
  const want = status.cams.length > 0 && document.visibilityState === 'visible';
  if (want === !!awake || !navigator.wakeLock) return;
  if (!want) { awake.release().catch(() => {}); awake = null; return; }
  try { awake = await navigator.wakeLock.request('screen'); awake.addEventListener('release', () => { awake = null; }); } catch { /* not available here */ }
}
setInterval(stayAwake, 3000);

translatePage();
await api('lang', { code: lang }).catch(() => {});
await listLuts(); await useLut(prefs.lut); await poll();
setInterval(poll, 400); requestAnimationFrame(frame);
