// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
// Texts. English is written in the code and in index.html, other languages are one JSON file each
// in ui/lang, shared with the Rust core. The key is the English text.
export const LANGS = { en: 'English', de: 'Deutsch' };

const KEY = 'delas_lang';
let stored = null;
try { stored = localStorage.getItem(KEY); } catch { /* works without storage */ }
/** English for everybody, until somebody chooses another language on the About page. */
export const lang = stored in LANGS ? stored : 'en';

let texts = {};
if (lang !== 'en') try { texts = await (await fetch(`lang/${lang}.json`)).json(); } catch { /* English then */ }

/** t('{count} cameras', { count: 2 }) */
export const t = (source, values = {}) => (texts[source] ?? source).replace(/\{(\w+)\}/g, (m, k) => values[k] ?? m);

export function setLang(code) {
  try { localStorage.setItem(KEY, code); } catch { /* only until the next start */ }
  location.reload();
}

/** Translates everything written in index.html. */
export function translatePage() {
  document.documentElement.lang = lang;
  const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  for (let n; (n = walk.nextNode());) { const s = n.data.trim(); if (s && texts[s]) n.data = n.data.replace(s, texts[s]); }
  for (const a of ['title', 'placeholder', 'aria-label']) for (const e of document.querySelectorAll(`[${a}]`)) e.setAttribute(a, t(e.getAttribute(a)));
}
