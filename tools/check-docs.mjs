// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
// Checks the documentation: every link inside the repository leads somewhere, every heading that is
// linked exists, every picture is used, and every source file carries its license.
// node tools/check-docs.mjs
import { existsSync, readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { dirname, join, normalize } from 'node:path';

const root = join(import.meta.dirname, '..');
const files = execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], { cwd: root, encoding: 'utf8' }).split('\n').filter(f => f && existsSync(join(root, f)));
const read = f => readFileSync(join(root, f), 'utf8');
const problems = [];

// GitHub turns headings into anchors like this.
const anchors = f => new Set([...read(f).replace(/```[\s\S]*?```/g, '').matchAll(/^#+ (.+)$/gm)].map(m => m[1].toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu, '').trim().replace(/\s/g, '-')));

const linked = new Set();
for (const f of files.filter(f => f.endsWith('.md'))) {
  const text = read(f).replace(/```[\s\S]*?```/g, '').replace(/`[^`\n]*`/g, '');
  for (const m of text.matchAll(/\]\(([^)\s]+)\)/g)) {
    const [path, anchor] = m[1].split('#');
    if (/^[a-z]+:/i.test(path)) continue;
    // Pages of GitHub itself, relative to /blob/main/ or to the front page.
    if (/(^|\/)(issues|releases)([/?]|$)/.test(path)) continue;
    const target = path ? normalize(join(dirname(f), path)) : f;
    linked.add(target);
    if (!existsSync(join(root, target))) problems.push(`${f}: ${m[1]} does not exist`);
    else if (anchor && !anchors(target).has(anchor)) problems.push(`${f}: no heading for ${m[1]}`);
  }
}
for (const f of files.filter(f => f.startsWith('docs/images/'))) if (!linked.has(f)) problems.push(`${f}: not used anywhere`);
for (const f of files.filter(f => /\.(rs|m?js|kts?|css|html|command)$/.test(f)))
  if (!read(f).slice(0, 400).includes('SPDX-License-Identifier: GPL-3.0-or-later')) problems.push(`${f}: the lines SPDX-License-Identifier and Copyright are missing`);

problems.forEach(p => console.log(p));
console.log(problems.length ? `${problems.length} problems` : 'Documentation and license lines are fine');
process.exit(problems.length ? 1 : 0);
