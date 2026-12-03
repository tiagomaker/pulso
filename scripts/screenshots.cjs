#!/usr/bin/env node
// Generates the docs/screenshots images with made-up data.
// The UI runs in headless Chromium with a mock API: no real data is read.
//
// Usage: node scripts/screenshots.cjs
//   PLAYWRIGHT_CORE=/path/to/playwright-core  (default: require('playwright-core'))
//   CHROMIUM=/path/to/chrome                  (default: Playwright's Chromium)
'use strict';

const fs = require('node:fs');
const http = require('node:http');
const path = require('node:path');
const { chromium } = require(process.env.PLAYWRIGHT_CORE || 'playwright-core');

const root = path.resolve(__dirname, '..');
const ui = path.join(root, 'src/ui');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2' };
let page = '';
const out = name => path.join(root, 'docs/screenshots', `${name}.png`);

// Runs inside the page, before pulso-api.js: mimics window.__TAURI__ with invented data.
function mock(options) {
  const now = Date.now();
  const minute = 60_000;
  const day = 86_400_000;
  const windows = (short, weekly, inMinutes, inDays) => [
    { key: 'short', percent: short, minutes: 300, reportedAt: now, resetsAt: now + inMinutes * minute, stale: false },
    { key: 'weekly', percent: weekly, minutes: 10080, reportedAt: now, resetsAt: now + inDays * day, stale: false },
  ];
  const row = (id, provider, kind, ago, project, message, reason = '') =>
    ({ id, sessionId: id, provider, kind, at: now - ago * minute, message, reason, name: '', project });
  const state = {
    snapshot: {
      at: now,
      providers: [
        { id: 'claude', name: 'Claude Code', model: 'claude-opus-5-5', tokens: 1_284_300, partial: false, found: true, windows: windows(46, 71, 97, 3), lastActivity: now },
        { id: 'codex', name: 'Codex', model: 'gpt-5-codex', tokens: 412_800, partial: false, found: true, windows: windows(23, 58, 164, 5), lastActivity: now },
        { id: 'gemini', name: 'Gemini', model: 'gemini-2.5-pro', tokens: 96_500, partial: false, found: true, windows: [], lastActivity: now },
        { id: 'ergo', name: 'Ergo', model: 'global.amazon.ergo-1.0', tokens: 238_100, partial: false, found: true, windows: [], lastActivity: now },
      ],
      rows: [
        row('r1', 'claude', 'waiting', 1, 'online-store', 'Can I run the migration on the test database before changing the orders screen?', 'approval'),
        row('r2', 'codex', 'done', 6, 'calendar-app', 'I fixed the reminder time zone and all 18 tests passed.'),
        row('r3', 'gemini', 'working', 9, 'recipe-site', 'Reviewing images that have no alt text.'),
        row('r4', 'claude', 'done', 31, 'reports', 'The report now exports dates and amounts in the local format.'),
        row('r5', 'codex', 'waiting', 47, 'inventory-api', 'Which endpoint should stay public?', 'input'),
        row('r6', 'claude', 'error', 88, 'blog', 'The build command failed with a type error.'),
      ],
      sources: [{ id: 'local', label: 'Windows', platform: 'win32' }, { id: 'wsl:Ubuntu:/home/alex', label: 'Ubuntu', platform: 'linux' }],
    },
    preferences: {
      pinned: true, notifications: true, private: false, discreet: false, taskbar: false, autostart: true,
      discreetCards: ['claude', 'codex', 'gemini'], setupDone: true, folders: [], ...options.preferences,
    },
    integrationStatus: { supported: true, claude: true, codex: false, targets: { claude: 'Ubuntu', codex: 'Ubuntu' } },
    problem: false,
  };
  const scan = {
    scan: {
      agents: [
        { id: 'claude', name: 'Claude Code', status: 'found', places: ['Windows', 'Ubuntu'] },
        { id: 'codex', name: 'Codex', status: 'found', places: ['Ubuntu'] },
        { id: 'gemini', name: 'Gemini', status: 'installed', places: [] },
      ],
      stopped: ['Debian'],
      wsl: true,
    },
    folders: [],
  };
  const listeners = [];
  const emit = () => listeners.forEach(listener => listener({ payload: structuredClone(state) }));
  const commands = {
    state: () => structuredClone(state),
    refresh: () => structuredClone(state),
    preference: ({ key, value }) => { state.preferences[key] = value; setTimeout(emit); },
    scan: () => new Promise(resolve => setTimeout(() => resolve(scan), 50)),
    integrate: () => structuredClone(state),
  };
  window.__TAURI__ = {
    core: { invoke: async (command, args) => (commands[command] || (() => null))(args || {}) },
    event: { listen: async (_name, listener) => { listeners.push(listener); return () => {}; } },
  };
}

async function shot(browser, name, { width, height, preferences = {}, prepare, ready = '.provider-card' }) {
  const context = await browser.newContext({
    viewport: { width, height }, deviceScaleFactor: 2, locale: 'en-US', timezoneId: 'America/New_York',
    reducedMotion: 'reduce',
  });
  const tab = await context.newPage();
  await tab.addInitScript(mock, { preferences });
  await tab.goto(page);
  await tab.waitForSelector(ready);
  await tab.evaluate(() => document.fonts.ready);
  if (prepare) await prepare(tab);
  await tab.waitForTimeout(250);
  await tab.screenshot({ path: out(name) });
  await context.close();
  console.log(`docs/screenshots/${name}.png`);
}

// The icons use CSS masks, which Chromium only applies to pages served over HTTP.
function serve() {
  const server = http.createServer((request, response) => {
    const file = path.join(ui, decodeURIComponent(new URL(request.url, 'http://x').pathname));
    if (!file.startsWith(ui) || !fs.existsSync(file) || !fs.statSync(file).isFile()) {
      response.writeHead(404).end();
      return;
    }
    response.writeHead(200, { 'content-type': types[path.extname(file)] || 'application/octet-stream' });
    fs.createReadStream(file).pipe(response);
  });
  return new Promise(resolve => server.listen(0, '127.0.0.1', () => resolve(server)));
}

(async () => {
  const server = await serve();
  page = `http://127.0.0.1:${server.address().port}/index.html`;
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM || undefined });
  try {
    await shot(browser, 'overview', { width: 420, height: 710 });
    await shot(browser, 'activity', { width: 420, height: 710, prepare: tab => tab.click('#activity-tab') });
    await shot(browser, 'preferences', { width: 420, height: 710, prepare: tab => tab.click('#settings-open') });
    await shot(browser, 'setup-assistant', {
      // First launch: the assistant opens on its own.
      width: 420, height: 710, preferences: { setupDone: false },
      prepare: tab => tab.waitForSelector('#setup-results:not([hidden])'),
    });
    await shot(browser, 'discreet-mode', { width: 300, height: 308, preferences: { discreet: true } });
    await shot(browser, 'taskbar-mode', { width: 62 + 136 * 3, height: 40, preferences: { taskbar: true }, ready: 'body.taskbar .bar' });
  } finally {
    await browser.close();
    server.close();
  }
})().catch(error => { console.error(error); process.exit(1); });
