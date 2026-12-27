// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
// Collects the license texts of all Rust libraries in the app. The file has to accompany every package.
// node tools/third-party.mjs > THIRD-PARTY-LICENSES.txt
import { execFileSync } from 'node:child_process';
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join } from 'node:path';

const meta = JSON.parse(execFileSync('cargo', ['metadata', '--locked', '--format-version', '1'], { maxBuffer: 1 << 28 }));
// Follow normal dependencies from the app; tools for building and testing are not part of the packages.
const nodes = new Map(meta.resolve.nodes.map(n => [n.id, n])), seen = new Set();
const queue = meta.packages.filter(p => p.name === 'dela-openset-view').map(p => p.id);
while (queue.length) {
  const id = queue.pop();
  if (seen.has(id)) continue;
  seen.add(id);
  for (const d of nodes.get(id).deps) if (d.dep_kinds.some(k => k.kind === null)) queue.push(d.pkg);
}
const own = new Set(meta.workspace_members);
const list = meta.packages.filter(p => seen.has(p.id) && !own.has(p.id)).sort((a, b) => a.name.localeCompare(b.name));
const texts = new Map(), without = [];
for (const p of list) {
  const dir = dirname(p.manifest_path);
  const files = readdirSync(dir).filter(f => /^(licen[cs]e|copying|notice|copyright|unlicense)/i.test(f) && !/\.(rs|html)$/.test(f));
  const read = files.flatMap(f => { try { return [readFileSync(join(dir, f), 'utf8').trim()]; } catch { return []; } });
  if (!read.length) without.push(p);
  for (const t of read) texts.set(t, [...(texts.get(t) ?? []), `${p.name} ${p.version}`]);
}
const line = '='.repeat(80);
console.log('dela OpenSet View contains the following libraries. Thank you to their authors.\n');
for (const p of list) console.log(`${p.name} ${p.version}  (${p.license ?? 'see its license file'})  ${p.repository ?? ''}`);
if (without.length) console.log(`\nThese come without a license file; the license named above applies:\n${without.map(p => `${p.name} (${(p.authors ?? []).join(', ') || 'authors: see repository'})`).join('\n')}`);
for (const [t, names] of texts) console.log(`\n${line}\n${[...new Set(names)].join(', ')}\n${line}\n\n${t}`);
