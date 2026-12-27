// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
// Waveform, RGB parade, vectorscope, histogram (Rec.709) from a 320×180 measuring picture.
import { SW, SH } from './gl.js';

const dims = { wave: [320, 160], parade: [320, 160], vector: [200, 200], hist: [320, 120] };

export function drawScope(canvas, kind, px) {
  const [w, h] = dims[kind];
  if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; canvas.style.width = kind === 'vector' ? 'min(26%,220px)' : ''; }
  const g = canvas.getContext('2d'), im = g.createImageData(w, h), d = im.data;
  const add = (x, y, r, gr, b) => { const o = (y * w + x) * 4; d[o] = Math.min(255, d[o] + r); d[o + 1] = Math.min(255, d[o + 1] + gr); d[o + 2] = Math.min(255, d[o + 2] + b); d[o + 3] = 255; };
  g.clearRect(0, 0, w, h);
  if (kind === 'wave' || kind === 'parade') {
    const y = v => Math.min(h - 1, Math.round((1 - v / 255) * (h - 1)));
    for (let i = 0, p = 0; p < SH; p++) for (let x = 0; x < SW; x++, i += 4) {
      if (kind === 'wave') { const l = .2126 * px[i] + .7152 * px[i + 1] + .0722 * px[i + 2]; add(x, y(l), 22, 30, 24); }
      else { const t = x / 3 | 0; add(t, y(px[i]), 60, 8, 8); add(107 + t, y(px[i + 1]), 8, 52, 8); add(213 + t, y(px[i + 2]), 14, 22, 70); }
    }
    g.putImageData(im, 0, 0);
    g.font = '9px -apple-system,sans-serif'; g.textBaseline = 'middle';
    for (const v of [0, 25, 50, 75, 100]) {
      const yy = Math.round((1 - v / 100) * (h - 1)) + .5;
      g.fillStyle = 'rgba(255,255,255,.18)'; g.fillRect(0, yy - .5, w, 1);
      g.fillStyle = 'rgba(255,255,255,.75)'; g.fillText(v, 2, Math.max(6, Math.min(h - 6, yy - 6)));
    }
  } else if (kind === 'vector') {
    const c = w / 2, r = c - 6;
    const at = (R, G, B) => { const Y = .2126 * R + .7152 * G + .0722 * B; return [c + (B - Y) / 1.8556 * 2 * r, c - (R - Y) / 1.5748 * 2 * r]; };
    for (let i = 0; i < px.length; i += 4) {
      const [x, y] = at(px[i] / 255, px[i + 1] / 255, px[i + 2] / 255);
      if (x >= 0 && y >= 0 && x < w && y < h) add(x | 0, y | 0, 20 + px[i] / 6, 20 + px[i + 1] / 6, 20 + px[i + 2] / 6);
    }
    g.putImageData(im, 0, 0);
    g.strokeStyle = 'rgba(255,255,255,.22)'; g.lineWidth = 1;
    g.beginPath(); g.arc(c, c, r, 0, 7); g.moveTo(c - r, c); g.lineTo(c + r, c); g.moveTo(c, c - r); g.lineTo(c, c + r); g.stroke();
    // Skin tone line (I axis, 123°)
    g.strokeStyle = '#f39200'; g.beginPath(); g.moveTo(c, c); g.lineTo(c + r * Math.cos(2.147), c - r * Math.sin(2.147)); g.stroke();
    g.font = '9px -apple-system,sans-serif'; g.textAlign = 'center'; g.textBaseline = 'middle'; g.fillStyle = 'rgba(255,255,255,.75)';
    for (const [n, R, G, B] of [['R', .75, 0, 0], ['G', 0, .75, 0], ['B', 0, 0, .75], ['Y', .75, .75, 0], ['M', .75, 0, .75], ['C', 0, .75, .75]]) {
      const [x, y] = at(R, G, B); g.strokeStyle = 'rgba(255,255,255,.4)'; g.strokeRect(x - 5, y - 5, 10, 10); g.fillText(n, x + 11, y);
    }
    g.textAlign = 'left';
  } else {
    const bins = [0, 1, 2].map(() => new Uint32Array(160));
    for (let i = 0; i < px.length; i += 4) for (let k = 0; k < 3; k++) bins[k][px[i + k] * 160 >> 8]++;
    // Do not scale with the edge values, otherwise a black area flattens everything
    const max = Math.max(1, ...bins.map(b => Math.max(...b.subarray(2, 158))));
    g.globalCompositeOperation = 'lighter';
    ['rgb(190,50,50)', 'rgb(40,150,50)', 'rgb(50,80,200)'].forEach((col, k) => { g.fillStyle = col; bins[k].forEach((n, x) => { const v = Math.min(1, n / max) * (h - 4); g.fillRect(x * 2, h - v, 2, v); }); });
    g.globalCompositeOperation = 'source-over';
  }
}
