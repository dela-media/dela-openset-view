// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
// 3D LUTs: reads .cube and has a built-in conversion V-Log/V-Gamut → Rec.709.
import { t } from './i18n.js';

export function parseCube(text) {
  let size = 0, min = [0, 0, 0], max = [1, 1, 1];
  const v = [];
  for (const raw of text.split(/\r?\n/)) {
    const l = raw.trim();
    if (!l || l[0] === '#') continue;
    if (/^[A-Z_]/i.test(l)) {
      const p = l.split(/\s+/);
      if (p[0] === 'LUT_1D_SIZE') throw t('This is a 1D LUT. Please use a 3D LUT (.cube).');
      if (p[0] === 'LUT_3D_SIZE') size = +p[1];
      if (p[0] === 'DOMAIN_MIN') min = p.slice(1, 4).map(Number);
      if (p[0] === 'DOMAIN_MAX') max = p.slice(1, 4).map(Number);
      continue;
    }
    const p = l.split(/\s+/);
    if (p.length >= 3) v.push(+p[0], +p[1], +p[2]);
  }
  if (!(size >= 2 && size <= 65)) throw t('LUT size is not supported (2 to 65).');
  if (v.length !== size ** 3 * 3 || v.some(Number.isNaN)) throw t('The LUT file is incomplete.');
  return { size, data: new Float32Array(v), min, max };
}

export const vlogToLin = v => v < 0.181 ? (v - 0.125) / 5.6 : 10 ** ((v - 0.598206) / 0.241514) - 0.00873;

export function builtin() {
  const n = 33, d = new Float32Array(n ** 3 * 3);
  // V-Gamut → Rec.709, computed from the primaries
  const m = [[1.806576, -0.695697, -0.110879], [-0.17009, 1.305955, -0.135865], [-0.025206, -0.154468, 1.179674]];
  // 18 % gray ends up at about 43 %, highlights roll off softly instead of clipping hard.
  const tone = x => { x = Math.max(0, x); const a = x * 0.86; return a <= 0.45 ? a : 0.45 + 0.55 * (1 - Math.exp(-(a - 0.45) / 0.9)); };
  let i = 0;
  for (let b = 0; b < n; b++) for (let g = 0; g < n; g++) for (let r = 0; r < n; r++) {
    const c = [r, g, b].map(x => vlogToLin(x / (n - 1)));
    for (const row of m) d[i++] = Math.min(1, tone(row[0] * c[0] + row[1] * c[1] + row[2] * c[2]) ** (1 / 2.2));
  }
  return { size: n, data: d, min: [0, 0, 0], max: [1, 1, 1] };
}
