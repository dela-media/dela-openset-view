// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
// Checks that every text in the code has a translation in every language, and that no translation is left over.
// node tools/check-lang.mjs
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const root = join(import.meta.dirname, '..');
const files = dir => readdirSync(join(root, dir), { withFileTypes: true, recursive: true }).filter(f => f.isFile()).map(f => join(f.parentPath, f.name));
const used = new Map();
const add = (text, where) => used.set(text, where);
const plain = s => s.replace(/\\(["'\\])/g, '$1');

for (const f of [...files('core/src'), ...files('app/src')].filter(f => f.endsWith('.rs') && !f.endsWith('i18n.rs')))
  for (const m of readFileSync(f, 'utf8').matchAll(/\btr!\(\s*"((?:[^"\\]|\\.)*)"/g)) add(plain(m[1]), f);
// White balance names, the interface translates them in named()
add('Fluorescent', 'ptp.rs');
const wb = readFileSync(join(root, 'core/src/wifi.rs'), 'utf8').match(/const WB[^=]*= \[([\s\S]*?)\];/)[1];
for (const m of wb.matchAll(/\("[^"]*",\s*"([^"]*)"\)/g)) if (!/^(Auto|White \d|Kelvin \d)$/.test(m[1])) add(m[1], 'wifi.rs WB');

for (const f of files('ui').filter(f => f.endsWith('.js') && !f.endsWith('i18n.js'))) {
  const s = readFileSync(f, 'utf8');
  for (const m of s.matchAll(/\bt\(\s*'((?:[^'\\]|\\.)*)'/g)) add(plain(m[1]), f);
  for (const m of s.matchAll(/\bt\(\w+ \? '((?:[^'\\]|\\.)*)' : '((?:[^'\\]|\\.)*)'/g)) { add(m[1], f); add(m[2], f); }
}
const html = readFileSync(join(root, 'ui/index.html'), 'utf8').split('<body>')[1];
const same = /^(USB-C:|Monitor|LUT|V-Log|Rec\.709|False Color|Zebra|Peaking|REC|4|✕|dela.*|[FZPX]|Waveform|Signal|[\d.:]+)$/;
for (const m of html.matchAll(/>([^<>]+)</g)) { const s = m[1].trim(); if (s && !same.test(s)) add(s, 'index.html'); }
for (const m of html.matchAll(/ (?:title|placeholder|aria-label)="([^"]+)"/g)) if (!same.test(m[1])) add(m[1], 'index.html');

let bad = 0;
for (const f of files('ui/lang')) {
  const c = JSON.parse(readFileSync(f, 'utf8'));
  const missing = [...used].filter(([k]) => !(k in c)), old = Object.keys(c).filter(k => !used.has(k));
  missing.forEach(([k, w]) => console.log(`${f}: missing: ${JSON.stringify(k)}  (${w.replace(root, '')})`));
  old.forEach(k => console.log(`${f}: no longer used: ${JSON.stringify(k)}`));
  bad += missing.length + old.length;
}
console.log(bad ? `${bad} problems` : `${used.size} texts, all translated`);
process.exit(bad ? 1 : 0);
