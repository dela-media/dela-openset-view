// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
// Connection to the core: through Tauri in the app, through HTTP during development.
const core = window.__TAURI__?.core;

async function http(cmd, args) {
  const r = await fetch('/api/' + cmd, { method: 'POST', body: JSON.stringify(args) });
  if (!r.ok) throw await r.text();
  return r;
}
export const api = async (cmd, args = {}) => core ? core.invoke('api', { cmd, args }) : (await http(cmd, args)).json();
export const bytes = async (cmd, args = {}) => {
  const b = core ? await core.invoke('bytes', { cmd, args }) : await (await http(cmd, args)).arrayBuffer();
  return b instanceof ArrayBuffer ? b : new Uint8Array(b).buffer;
};

/** Opens one of the project's pages in the system browser. The app checks the name again, see app/src/lib.rs. */
const PAGES = { home: 'https://dela-media.com', source: 'https://github.com/dela-media/dela-openset-view' };
export const openPage = page => core ? api('open', { page }) : window.open(PAGES[page], '_blank', 'noopener');
