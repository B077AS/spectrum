'use strict';

const T = window.__TAURI__;
const { invoke } = T.core;
const $ = (id) => document.getElementById(id);

const state = {
  presets: [],
  folders: [],
  selected: null, // path of the selected folder
  tint: { h: 212, s: 78, l: 58 }, // what the controls show (not saved until Apply)
  pasted: null, // { tint, hex }: the exact color code the user typed, shown while the color is unchanged
  update: null,
  info: null,
};

/* ---------- color helpers ---------- */

const hsl = (t) => `hsl(${t.h} ${t.s}% ${t.l}%)`;
const sameTint = (a, b) => a.h === b.h && a.s === b.s && a.l === b.l;

function hslToRgb(h, s, l) {
  s /= 100; l /= 100;
  const k = (n) => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = (n) => l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
  return [f(0), f(8), f(4)].map((v) => Math.round(v * 255));
}

function rgbToTint(r, g, b) {
  r /= 255; g /= 255; b /= 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b);
  const l = (max + min) / 2, d = max - min;
  let h = 0, s = 0;
  if (d > 1e-6) {
    s = d / (1 - Math.abs(2 * l - 1));
    if (max === r) h = ((g - b) / d + 6) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h *= 60;
  }
  return { h: Math.round(h) % 360, s: Math.round(s * 100), l: Math.min(96, Math.max(4, Math.round(l * 100))) };
}

function toHex(t) {
  return '#' + hslToRgb(t.h, t.s, t.l).map((v) => v.toString(16).padStart(2, '0')).join('').toUpperCase();
}

/** #RGB, #RRGGBB (with or without #, alpha ignored), rgb(r, g, b) or "r, g, b", hsl(h, s%, l%). null if it is none of these. */
function parseColor(text) {
  const s = text.trim().toLowerCase();
  if (!s) return null;
  let m = s.match(/^hsla?\(\s*(\d{1,3})(?:deg)?[\s,]+(\d{1,3})%?[\s,]+(\d{1,3})%?(?:[\s,/]+[\d.]+%?)?\s*\)$/);
  if (m) {
    const [h, sat, l] = [+m[1], +m[2], +m[3]];
    return h <= 360 && sat <= 100 && l <= 100 ? { h: h % 360, s: sat, l: Math.min(96, Math.max(4, l)) } : null;
  }
  m = s.match(/^#?([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})$/);
  if (m) {
    let hex = m[1];
    if (hex.length === 3) hex = [...hex].map((c) => c + c).join('');
    const n = parseInt(hex.slice(0, 6), 16);
    return { ...rgbToTint((n >> 16) & 255, (n >> 8) & 255, n & 255), hex: '#' + hex.slice(0, 6).toUpperCase() };
  }
  m = s.match(/^(?:rgba?)?\(?\s*(\d{1,3})[\s,]+(\d{1,3})[\s,]+(\d{1,3})(?:[\s,/]+[\d.]+%?)?\s*\)?$/);
  if (m && [m[1], m[2], m[3]].every((v) => +v <= 255)) {
    const hex = '#' + [m[1], m[2], m[3]].map((v) => (+v).toString(16).padStart(2, '0')).join('').toUpperCase();
    return { ...rgbToTint(+m[1], +m[2], +m[3]), hex };
  }
  return null;
}

/* ---------- helpers ---------- */

const iconCache = new Map();

function iconUrl(tint, size) {
  const key = `${tint.h},${tint.s},${tint.l},${size}`;
  if (!iconCache.has(key)) {
    iconCache.set(key, invoke('preview', { tint, size }).catch(() => ''));
  }
  return iconCache.get(key);
}

let statusTimer = null;

/** Confirmations fade after a few seconds; errors stay until the next action. */
function setStatus(text, kind) {
  const el = $('status');
  clearTimeout(statusTimer);
  el.textContent = text || '';
  el.className = 'status' + (kind ? ' ' + kind : '');
  if (text && kind === 'ok') {
    statusTimer = setTimeout(() => { el.textContent = ''; el.className = 'status'; }, 3000);
  }
}

const current = () => state.folders.find((f) => f.path === state.selected) || null;

/* ---------- rendering ---------- */

function renderList() {
  const ul = $('list');
  ul.textContent = '';
  if (!state.folders.length) {
    const li = document.createElement('li');
    li.className = 'list-empty';
    li.textContent = 'No colored folders yet.';
    ul.append(li);
    return;
  }
  for (const f of state.folders) {
    const li = document.createElement('li');
    const b = document.createElement('button');
    b.className = 'row-item' + (f.path === state.selected ? ' sel' : '') + (f.exists ? '' : ' gone');
    b.title = f.path;
    b.addEventListener('click', () => select(f.path));
    const img = document.createElement('img');
    img.alt = '';
    iconUrl(f.tint, 48).then((u) => { img.src = u; });
    const text = document.createElement('div');
    text.className = 'row-text';
    const name = document.createElement('div');
    name.className = 'row-name';
    name.textContent = f.name;
    const path = document.createElement('div');
    path.className = 'row-path';
    path.textContent = f.path;
    text.append(name, path);
    b.append(img, text);
    li.append(b);
    ul.append(li);
  }
}

function renderSwatches() {
  const box = $('swatches');
  box.textContent = '';
  for (const p of state.presets) {
    const b = document.createElement('button');
    b.className = 'swatch' + (sameTint(p.tint, state.tint) ? ' sel' : '');
    b.setAttribute('aria-label', p.name);
    b.title = p.name;
    b.style.background = hsl(p.tint);
    b.addEventListener('click', () => { state.tint = { ...p.tint }; renderEditor(); });
    box.append(b);
  }
}

async function renderEditor() {
  const f = current();
  $('empty').hidden = !!f;
  $('editor').hidden = !f;
  if (!f) return;
  const t = state.tint;
  $('name').textContent = f.name;
  $('path').textContent = f.path;
  $('missing').hidden = f.exists;
  $('hue').value = t.h;
  $('sat').value = t.s;
  $('lig').value = t.l;
  $('hue-v').textContent = t.h + '\u00b0';
  $('sat-v').textContent = t.s + '%';
  $('lig-v').textContent = t.l + '%';
  $('sat').style.background = `linear-gradient(90deg, hsl(${t.h} 0% ${t.l}%), hsl(${t.h} 100% ${t.l}%))`;
  $('lig').style.background = `linear-gradient(90deg, hsl(${t.h} ${t.s}% 4%), hsl(${t.h} ${t.s}% 50%), hsl(${t.h} ${t.s}% 96%))`;
  $('code-dot').style.background = hsl(t);
  const code = $('code');
  if (document.activeElement !== code) {
    code.value = state.pasted && sameTint(state.pasted.tint, t) ? state.pasted.hex : toHex(t);
    code.classList.remove('bad');
  }
  $('apply').disabled = !f.exists || sameTint(f.tint, t);
  renderSwatches();
  const url = await iconUrl(t, 256);
  if (state.tint === t) $('preview').src = url;
}

function render() {
  renderList();
  renderEditor();
}

/* ---------- actions ---------- */

async function refresh() {
  state.folders = await invoke('list_folders');
  if (state.selected && !current()) state.selected = null;
  render();
}

function select(path) {
  state.selected = path;
  const f = current();
  if (f) state.tint = { ...f.tint };
  setStatus('');
  render();
}

async function addFolders(paths) {
  let last = null;
  for (const p of paths) {
    try {
      const v = await invoke('apply_color', { path: p, tint: state.tint });
      last = v.path;
    } catch (e) {
      setStatus(String(e), 'err');
    }
  }
  await refresh();
  if (last) {
    select(last);
    setStatus('Added. Pick another color if you like.', 'ok');
  }
}

async function pickFolders() {
  const chosen = await T.dialog.open({ directory: true, multiple: true, title: 'Choose folders to color' });
  if (!chosen) return;
  await addFolders(Array.isArray(chosen) ? chosen : [chosen]);
}

async function apply() {
  const f = current();
  if (!f) return;
  try {
    const v = await invoke('apply_color', { path: f.path, tint: state.tint });
    await refresh();
    select(v.path);
    setStatus('Saved. Explorer updated.', 'ok');
  } catch (e) {
    setStatus(String(e), 'err');
  }
}

async function resetSelected() {
  const f = current();
  if (!f) return;
  try {
    await invoke('reset_folder', { path: f.path });
    state.selected = null;
    await refresh();
    setStatus('');
  } catch (e) {
    setStatus(String(e), 'err');
  }
}

async function resetAll() {
  if (!state.folders.length) return;
  const ok = await T.dialog.ask(`Set all ${state.folders.length} folder(s) back to their default color?`, { title: 'Spectrum', kind: 'warning' });
  if (!ok) return;
  try {
    await invoke('reset_all');
    state.selected = null;
    await refresh();
  } catch (e) {
    setStatus(String(e), 'err');
  }
}

/* ---------- settings ---------- */

async function openSettings() {
  state.info = await invoke('app_info');
  $('s-version').textContent = await T.app.getVersion();
  $('s-exe').textContent = state.info.exe;
  $('s-store').textContent = state.info.store_file;
  $('s-icons').textContent = state.info.icons_dir;
  $('s-log').textContent = state.info.log_file;
  $('menu').checked = await invoke('menu_enabled');
  $('modal').hidden = false;
  $('close-settings').focus();
}

function closeSettings() {
  $('modal').hidden = true;
  $('open-settings').focus();
}

async function reveal(which) {
  const i = state.info;
  const path = { store: i.store_file, icons: i.icons_dir, log: i.log_file }[which];
  try {
    await invoke('reveal', { path });
  } catch (e) {
    $('update').textContent = String(e);
  }
}

/* ---------- updates ---------- */

function setUpdateText(text) { $('update').textContent = text || ''; }

async function checkForUpdates(manual) {
  if (manual) setUpdateText('Checking\u2026');
  try {
    const update = await T.updater.check();
    if (!update) {
      setUpdateText(manual ? 'You are up to date.' : '');
      return;
    }
    state.update = update;
    setUpdateText(`Version ${update.version} is available.`);
    $('banner-text').textContent = `Spectrum ${update.version} is available.`;
    $('banner').hidden = false;
  } catch (e) {
    // A silent check that fails (offline, no release yet) is not worth a message.
    setUpdateText(manual ? `Could not check for updates: ${e}` : '');
  }
}

async function installUpdate() {
  const u = state.update;
  if (!u) return;
  $('install').disabled = true;
  let total = 0, got = 0;
  try {
    await u.downloadAndInstall((ev) => {
      if (ev.event === 'Started') total = ev.data.contentLength || 0;
      if (ev.event === 'Progress') {
        got += ev.data.chunkLength;
        $('banner-text').textContent = total ? `Downloading\u2026 ${Math.round((got / total) * 100)}%` : 'Downloading\u2026';
      }
      if (ev.event === 'Finished') $('banner-text').textContent = 'Installing\u2026';
    });
    await T.process.relaunch();
  } catch (e) {
    $('banner-text').textContent = `Update failed: ${e}`;
    $('install').disabled = false;
  }
}

/* ---------- wiring ---------- */

async function init() {
  // Asked for together, and the list is drawn as soon as it is here: nothing below has to finish first.
  const version = T.app.getVersion().then((v) => { $('version').textContent = 'v' + v; });
  const presets = invoke('list_presets').then((p) => { state.presets = p; });
  const firstList = presets.then(refresh);

  $('add').addEventListener('click', pickFolders);
  $('add-empty').addEventListener('click', pickFolders);
  $('apply').addEventListener('click', apply);
  $('reset').addEventListener('click', resetSelected);
  $('reset-all').addEventListener('click', resetAll);
  $('check').addEventListener('click', () => checkForUpdates(true));
  $('install').addEventListener('click', installUpdate);
  $('later').addEventListener('click', () => { $('banner').hidden = true; });
  $('open-settings').addEventListener('click', openSettings);
  $('close-settings').addEventListener('click', closeSettings);
  $('modal').addEventListener('mousedown', (e) => { if (e.target === $('modal')) closeSettings(); });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !$('modal').hidden) closeSettings(); });
  for (const b of document.querySelectorAll('[data-reveal]')) b.addEventListener('click', () => reveal(b.dataset.reveal));
  $('menu').addEventListener('change', async (e) => {
    try { await invoke('set_menu_enabled', { enabled: e.target.checked }); }
    catch (err) { e.target.checked = !e.target.checked; setUpdateText(String(err)); }
  });

  for (const id of ['hue', 'sat', 'lig']) {
    $(id).addEventListener('input', () => {
      state.tint = { h: +$('hue').value, s: +$('sat').value, l: +$('lig').value };
      renderEditor();
    });
  }
  const code = $('code');
  code.addEventListener('input', () => {
    const t = parseColor(code.value);
    code.classList.toggle('bad', !t && code.value.trim() !== '');
    if (t) {
      state.tint = { h: t.h, s: t.s, l: t.l };
      state.pasted = t.hex ? { tint: state.tint, hex: t.hex } : null;
      renderEditor();
    }
  });
  code.addEventListener('blur', () => renderEditor()); // back to the canonical #RRGGBB
  code.addEventListener('keydown', (e) => { if (e.key === 'Enter') { code.blur(); if (!$('apply').disabled) apply(); } });

  // Folders dropped on the window.
  await T.webview.getCurrentWebview().onDragDropEvent((ev) => {
    const p = ev.payload;
    if (p.type === 'enter' || p.type === 'over') $('drop').classList.add('over');
    else if (p.type === 'leave') $('drop').classList.remove('over');
    else if (p.type === 'drop') { $('drop').classList.remove('over'); addFolders(p.paths); }
  });

  // "Custom color..." in the right-click menu, and changes made from it while this window is open.
  await T.event.listen('pick', (ev) => handlePick(ev.payload));
  window.addEventListener('focus', refresh);

  await Promise.all([version, firstList]);
  const pending = await invoke('take_pending_pick');
  if (pending) handlePick(pending);

  setTimeout(() => checkForUpdates(false), 5000);
  setInterval(() => checkForUpdates(false), 6 * 60 * 60 * 1000);
}

async function handlePick(path) {
  await refresh();
  const f = state.folders.find((x) => x.path.toLowerCase() === String(path).toLowerCase());
  if (f) select(f.path);
  else await addFolders([path]);
}

init().catch((e) => setStatus(String(e), 'err'));
