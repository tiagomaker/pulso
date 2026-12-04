'use strict';

const $ = id => document.getElementById(id);
const api = window.pulso;
const agents = { claude: 'Claude Code', codex: 'Codex', gemini: 'Gemini' };
// Ergo is not an agent of its own: its card appears once a Codex session runs on Amazon Ergo.
const providerIcons = { claude: 'claude', codex: 'terminal', gemini: 'sparkle', ergo: 'bolt' };
const ROTATE_MS = 6000;
// Pointer travel that turns a click on the taskbar strip into a drag.
const DRAG_THRESHOLD = 4;
const DOUBLE_CLICK_MS = 500;
// How long the details panel stays open after the pointer leaves the window.
const POPUP_LINGER_MS = 1200;
const i18n = window.i18n;
const { t, translateError } = i18n;
// Set by applyLanguage, together with the language they format for.
let compact, exact, hour, date, fullDate;
let language = null;
const state = { snapshot: null, preferences: { pinned: true, notifications: true, private: false, discreet: false, taskbar: false, autostart: false,
    language: 'en', discreetCards: Object.keys(agents) },
  integrationStatus: { supported: false, claude: false, codex: false }, problem: false };

const settings = $('settings');
const details = $('details');
const setup = $('setup');
let demo = null;
let view = 'overview';
let filter = 'all';
let detailId = '';
let lastRender = '';
let integrationBusy = false;
let slide = 0;
let carouselTimer = null;
let carouselPaused = false;
let discreetPending = null;
let taskbarPending = null;
let lastBar = '';
let drag = null;
// The agent whose details are open over the taskbar strip, as { id, at }.
let popup = null;
let popupHeight = 0;
let popupTimer = null;
let lastPopup = '';
let setupScan = null;
let setupBusy = false;
let setupOffered = false;
let lastSetup = '';

function element(tag, className, content) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (content) node.textContent = content;
  return node;
}

function icon(name) {
  const node = element('span', `icon i-${name}`);
  node.setAttribute('aria-hidden', 'true');
  return node;
}

// Formatters and static text follow the language preference; English until the app says otherwise.
function applyLanguage(next) {
  const chosen = i18n.setLanguage(next);
  if (chosen === language) return;
  language = chosen;
  const portuguese = chosen === 'pt-BR';
  const locale = portuguese ? 'pt-BR' : 'en-US';
  compact = new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 });
  exact = new Intl.NumberFormat(locale);
  hour = new Intl.DateTimeFormat(locale, { hour: portuguese ? '2-digit' : 'numeric', minute: '2-digit' });
  date = new Intl.DateTimeFormat(locale, { day: '2-digit', month: '2-digit' });
  fullDate = new Intl.DateTimeFormat(locale, { dateStyle: 'medium', timeStyle: 'short' });
  document.documentElement.lang = chosen;
  i18n.apply(document);
  if (demo) demo = sampleData();
  // An error on screen was written in the previous language.
  if (settings.open) connectorNotice();
}

function labelFor(row) {
  if (row.kind === 'waiting') return t({ approval: 'Waiting for approval', input: 'Waiting for a reply' }[row.reason] || 'Waiting for you');
  return t({ done: 'Response complete', working: 'In progress', error: 'Session error', stopped: 'Session interrupted' }[row.kind]);
}

function descriptionFor(row) {
  if (row.kind === 'waiting') return t(row.reason === 'approval' ? 'Open the session in the agent to review the request.' : 'Open the session in the agent to reply.');
  return t({ working: 'The agent is working on the task.', done: 'The agent finished responding.',
    error: 'Check the details in the agent session.', stopped: 'The run was interrupted.' }[row.kind]);
}

function relativeTime(at) {
  const elapsed = Math.max(0, Date.now() - at);
  if (elapsed < 60_000) return t('now');
  if (elapsed < 3_600_000) return `${Math.floor(elapsed / 60_000)} min`;
  if (elapsed < 86_400_000) return `${Math.floor(elapsed / 3_600_000)} h`;
  return date.format(at);
}

function quotaLabel(key, value) {
  if (key === 'spend') return t('Spend');
  const minutes = value?.minutes ?? (key === 'short' ? 300 : 10080);
  if (minutes === 1440) return t('1 day');
  if (minutes >= 1440 && minutes % 1440 === 0) return t('{count} days', { count: minutes / 1440 });
  if (minutes >= 60 && minutes % 60 === 0) return `${minutes / 60} h`;
  return `${minutes} min`;
}

// "3 d 4 h", "3 h 12 min" or "8 min" until a quota renews.
function timeUntil(milliseconds) {
  const minutes = Math.max(1, Math.ceil(milliseconds / 60_000));
  if (minutes >= 1440) {
    const hours = Math.floor(minutes % 1440 / 60);
    return `${Math.floor(minutes / 1440)} d${hours ? ` ${hours} h` : ''}`;
  }
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h${minutes % 60 ? ` ${minutes % 60} min` : ''}`;
}

// With `countdown`, the reset label also says how long is left.
function quotaLine(key, quota, countdown = false) {
  const line = element('div', 'quota-line');
  const title = quotaLabel(key, quota);
  const known = quota && !quota.stale;
  const header = element('div', 'quota-heading');
  const progress = element('progress', 'meter');
  progress.max = 100;
  progress.value = known ? quota.percent : 0;
  progress.classList.toggle('no-value', !known);
  progress.classList.toggle('warning', known && quota.percent >= 80);
  progress.classList.toggle('critical', known && quota.percent >= 95);
  progress.setAttribute('aria-label', t('Limit used ({title})', { title }));
  if (!known) progress.setAttribute('aria-hidden', 'true');

  header.append(element('span', '', title), element('span', '', known ? `${exact.format(Math.round(quota.percent))}%` : '—'));
  let reset = '\u00a0';
  const left = quota?.resetsAt - Date.now();
  if (quota?.stale || (countdown && left <= 0)) reset = t('Waiting for data');
  else if (quota?.resetsAt) {
    const today = date.format(quota.resetsAt) === date.format(new Date());
    if (countdown) {
      const when = today ? hour.format(quota.resetsAt) : `${date.format(quota.resetsAt)} ${hour.format(quota.resetsAt)}`;
      reset = t('Resets in {duration} · {when}', { duration: timeUntil(left), when });
    } else reset = t('Resets {when}', { when: today ? hour.format(quota.resetsAt) : date.format(quota.resetsAt) });
    line.title = t('Resets on {date}', { date: fullDate.format(quota.resetsAt) });
  }
  line.append(header, progress, element('span', 'reset-label', reset));
  return line;
}

function providerCard(provider) {
  const card = element('article', `provider-card ${provider.id}`);
  const heading = element('div', 'provider-head');
  const badge = element('span', 'provider-icon');
  badge.append(icon(providerIcons[provider.id] || 'terminal'));
  const title = element('div', 'provider-title');
  title.append(element('h3', '', provider.name), modelLabel(provider));
  heading.append(badge, title);

  const total = element('div', 'provider-total');
  const amount = element('strong', 'token-number');
  const parts = provider.found ? compact.formatToParts(provider.tokens) : [{ type: 'integer', value: '—' }];
  for (const part of parts) {
    amount.append(part.type === 'compact' ? element('small', '', part.value) : document.createTextNode(part.value));
  }
  if (provider.found) amount.title = t('{count} local tokens recorded today', { count: exact.format(provider.tokens) });
  const label = provider.partial ? 'Tokens today · partial' : provider.found ? 'Tokens today' : 'No local sessions';
  total.append(amount, element('span', 'token-label', t(label)));

  const quota = element('div', 'quota');
  const windows = new Map(provider.windows.map(window => [window.key, window]));
  for (const key of ['short', 'weekly', 'spend']) {
    if (key !== 'spend' || windows.has(key)) quota.append(quotaLine(key, windows.get(key)));
  }
  card.append(heading, total, quota);
  if (!provider.windows.length) {
    const notice = limitsNotice(provider, openSettings);
    if (notice.tagName === 'BUTTON') notice.id = 'claude-limits';
    card.append(notice);
  }
  return card;
}

// The model under the agent's name. Private mode comes first: the app sends no model then.
function modelLabel(provider) {
  const model = provider.model || '';
  const text = state.preferences.private ? t('Hidden') : model || t('Model not reported');
  const label = element('small', 'provider-model', text);
  label.classList.toggle('missing', !model);
  label.title = model && !state.preferences.private ? model : t('Model');
  return label;
}

// What to show when an agent reported no limits.
function limitsNotice(provider, setUp) {
  if (provider.id === 'claude' && !state.integrationStatus.claude) {
    const link = element('button', 'text-button', t('Set up limits'));
    link.addEventListener('click', setUp);
    return link;
  }
  if (provider.id === 'ergo') {
    const message = element('small', 'reset-label', t('Billed per token'));
    message.title = t('Ergo runs in Codex through Amazon Bedrock, which bills per token and has no quota windows.');
    return message;
  }
  const gemini = provider.id === 'gemini';
  const message = element('small', 'reset-label', t(gemini ? 'No limits reported' : 'Limits appear after use'));
  message.title = t(gemini ? 'Gemini CLI does not record quotas in its local files.'
    : 'Quotas appear after a reply in a session on a plan that provides limits.');
  return message;
}

function shortWindow(quota, key) {
  const minutes = quota?.minutes ?? (key === 'short' ? 300 : 10080);
  if (minutes >= 1440 && minutes % 1440 === 0) return `${minutes / 1440}d`;
  if (minutes >= 60 && minutes % 60 === 0) return `${minutes / 60}h`;
  return `${minutes}m`;
}

// One agent in the taskbar strip: two tiny meters when the plan reports limits, today's tokens otherwise.
function barItem(provider) {
  const item = element('div', `bar-item ${provider.id}`);
  const badge = element('span', 'bar-icon');
  badge.append(icon(providerIcons[provider.id] || 'terminal'));
  const lines = element('div', 'bar-lines');
  const windows = new Map(provider.windows.map(window => [window.key, window]));
  const tokens = provider.found ? t('{count} tokens today', { count: compact.format(provider.tokens) }) : t('No sessions today');
  const tips = [provider.name, tokens];
  if (provider.model && !state.preferences.private) tips.splice(1, 0, provider.model);
  if (windows.has('short') || windows.has('weekly')) {
    for (const key of ['short', 'weekly']) {
      const quota = windows.get(key);
      const known = quota && !quota.stale;
      const line = element('div', 'bar-line');
      const progress = element('progress', 'meter');
      progress.max = 100;
      progress.value = known ? quota.percent : 0;
      progress.classList.toggle('no-value', !known);
      progress.classList.toggle('warning', known && quota.percent >= 80);
      progress.classList.toggle('critical', known && quota.percent >= 95);
      const percent = known ? `${Math.round(quota.percent)}%` : '—';
      line.append(element('span', 'bar-key', shortWindow(quota, key)), progress, element('span', 'bar-value', percent));
      lines.append(line);
      tips.push(`${quotaLabel(key, quota)}: ${percent}`);
    }
  } else {
    lines.classList.add('tokens');
    lines.append(element('strong', '', provider.found ? compact.format(provider.tokens) : '—'), element('span', 'bar-key', t('tokens today')));
  }
  // The empty title keeps the strip's own tooltip from covering the open details.
  item.title = popup ? '' : tips.join('\n');
  item.dataset.agent = provider.id;
  item.classList.toggle('active', popup?.id === provider.id);
  item.append(badge, lines);
  return item;
}

function renderBar(providers) {
  const cards = providers.filter(provider => carouselCards().includes(provider.id));
  const signature = JSON.stringify([language, popup?.id, cards]);
  if (signature === lastBar) return;
  lastBar = signature;
  $('bar-items').replaceChildren(...cards.map(barItem));
}

function panelRow(label, value) {
  const row = element('div', 'panel-row');
  row.append(element('span', '', label), element('strong', '', value));
  return row;
}

// The fuller view of one agent: its model, when each limit renews and today's tokens.
function panelContent(provider, ergo) {
  const head = element('div', 'panel-head');
  const badge = element('span', 'provider-icon');
  badge.append(icon(providerIcons[provider.id] || 'terminal'));
  const close = element('button', 'icon-button');
  close.type = 'button';
  close.title = t('Close details');
  close.setAttribute('aria-label', t('Close details'));
  close.append(icon('close'));
  close.addEventListener('click', dismissPopup);
  head.append(badge, element('h3', '', provider.name), close);

  // Private mode comes first: the app sends no model then.
  const model = state.preferences.private ? t('Hidden') : provider.model || t('Not reported');
  const windows = new Map(provider.windows.map(window => [window.key, window]));
  const limits = windows.size
    ? ['short', 'weekly', 'spend'].filter(key => key !== 'spend' || windows.has(key)).map(key => quotaLine(key, windows.get(key), true))
    : [limitsNotice(provider, async () => { await setTaskbar(false); openSettings(); })];
  const tokens = panelRow(t(provider.partial ? 'Tokens today · partial' : 'Tokens today'),
    provider.found ? compact.format(provider.tokens) : '—');
  // The strip has no Ergo item, so Codex's details also say what ran on Ergo today.
  const extra = provider.id === 'codex' && ergo ? [panelRow(t('Ergo today'), compact.format(ergo.tokens))] : [];
  return [head, panelRow(t('Model'), model), ...limits, tokens, ...extra];
}

function renderPopup(providers) {
  if (!popup) return;
  const provider = providers.find(item => item.id === popup.id && carouselCards().includes(item.id));
  if (!provider) return closePopup();
  // The minute keeps the countdown current.
  const ergo = providers.find(item => item.id === 'ergo');
  const signature = JSON.stringify([language, provider, ergo?.tokens, state.preferences.private, state.integrationStatus.claude,
    Math.floor(Date.now() / 60_000)]);
  if (signature === lastPopup) return;
  lastPopup = signature;
  const panel = $('bar-panel');
  panel.className = `bar-panel ${provider.id}`;
  panel.setAttribute('aria-label', provider.name);
  panel.replaceChildren(...panelContent(provider, ergo));
  panel.hidden = false;
  fitPopup();
}

// The app grows the window by the panel's height, away from the taskbar, and says where the strip ended up.
function fitPopup() {
  const height = $('bar-panel').offsetHeight;
  if (height === popupHeight) return;
  popupHeight = height;
  api.barPopup(height).then(layout => {
    if (!popup || !layout) return;
    document.documentElement.style.setProperty('--bar-height', `${layout.barHeight}px`);
    document.body.classList.toggle('popup-below', layout.below);
  }).catch(() => {});
}

function togglePopup(id) {
  const now = Date.now();
  if (popup?.id === id) {
    // The second click of a double click leaves the panel alone: the double click opens Pulso.
    if (now - popup.at >= DOUBLE_CLICK_MS) dismissPopup();
    return;
  }
  // Read before the window grows, while it is still as tall as the strip.
  if (!document.body.classList.contains('popup-open')) {
    document.documentElement.style.setProperty('--bar-height', `${window.innerHeight}px`);
    document.body.classList.add('popup-open');
  }
  popup = { id, at: now };
  lastPopup = '';
  render();
}

function closePopup() {
  clearTimeout(popupTimer);
  if (!popup) return;
  popup = null;
  popupHeight = 0;
  lastBar = '';
  $('bar-panel').hidden = true;
  // The strip stays pinned to its edge until the window has shrunk back.
  const settle = () => { if (!popup) document.body.classList.remove('popup-open', 'popup-below'); };
  api.barPopup(0).then(settle, settle);
}

function dismissPopup() {
  closePopup();
  render();
}

function rowMeta(row) {
  return [agents[row.provider], row.name || row.project].filter(Boolean).join(' · ');
}

function openDetail(row) {
  detailId = row.id;
  updateDetail(row);
  details.showModal();
}

function updateDetail(row) {
  $('detail-title').textContent = labelFor(row);
  $('detail-meta').textContent = `${rowMeta(row)} · ${fullDate.format(row.at)}`;
  $('detail-text').textContent = row.message || descriptionFor(row);
}

function eventRow(row) {
  const button = element('button', `event ${row.kind}`);
  button.type = 'button';
  button.dataset.row = row.id;
  const glyph = element('span', 'event-icon');
  glyph.append(icon({ waiting: 'clock', working: 'bolt', done: 'check', error: 'alert', stopped: 'stop' }[row.kind]));
  const title = element('span', 'event-main');
  title.append(element('strong', '', labelFor(row)), element('span', 'event-meta', rowMeta(row)));
  if (row.message) title.append(element('span', 'event-message', row.message.replaceAll('\n', ' ')));
  const trailing = element('span', 'event-end');
  const time = element('time', 'event-time', relativeTime(row.at));
  time.dateTime = new Date(row.at).toISOString();
  time.title = fullDate.format(row.at);
  trailing.append(time, icon('right'));
  button.append(glyph, title, trailing);
  button.addEventListener('click', () => openDetail(row));
  return button;
}

function emptyState(hasSnapshot, filtered) {
  const group = element('div', 'empty');
  group.append(icon('activity'));
  if (!hasSnapshot) {
    const text = state.problem ? 'Session reading will resume shortly.' : 'Reading local sessions…';
    group.append(element('p', '', t(text)));
    return group;
  }
  group.append(element('p', '', t(filtered ? 'No sessions with this status.' : 'Open Claude Code, Codex or Gemini CLI to follow a session here.')));
  if (!filtered && !demo) {
    const button = element('button', 'text-button', t('View demo'));
    button.addEventListener('click', toggleDemo);
    group.append(button);
  }
  return group;
}

function recentRows(rows) {
  const firstOfEach = ['waiting', 'done', 'working'].map(kind => rows.find(row => row.kind === kind)).filter(Boolean);
  return [...firstOfEach, ...rows.filter(row => !firstOfEach.includes(row))].slice(0, 3);
}

function render() {
  const display = demo || state.snapshot;
  let rows = display?.rows || [];
  if (demo && state.preferences.private) rows = rows.map(row => ({ ...row, project: '', name: '', message: '' }));
  const providers = display?.providers || Object.entries(agents).map(([id, name]) => ({ id, name, windows: [], found: false }));
  const now = Date.now();
  const waiting = rows.filter(row => row.kind === 'waiting').length;
  const discreet = isDiscreet();
  const cards = discreet ? providers.filter(provider => carouselCards().includes(provider.id)) : providers;
  const signature = JSON.stringify([language, view, filter, Boolean(demo), Boolean(display), state.problem, state.integrationStatus.claude,
    Math.floor(now / 60_000), discreet, cards, rows, state.preferences.private]);
  const taskbar = isTaskbar();
  document.body.classList.toggle('discreet', discreet);
  document.body.classList.toggle('taskbar', taskbar);
  if (taskbar) {
    renderBar(providers);
    renderPopup(providers);
  } else closePopup();

  if (signature !== lastRender) {
    const focus = document.activeElement?.dataset.row;
    const activeId = document.activeElement?.id;
    const position = $('content').scrollTop;
    lastRender = signature;
    $('providers').replaceChildren(...cards.map(providerCard));
    $('providers').classList.toggle('odd', cards.length % 2 === 1);
    renderCarousel();
    const recent = recentRows(rows);
    $('recent-list').replaceChildren(...(recent.length ? recent.map(eventRow) : [emptyState(Boolean(display), false)]));
    const matches = filter === 'all' ? rows : rows.filter(row => row.kind === filter);
    $('full-list').replaceChildren(...(matches.length ? matches.map(eventRow) : [emptyState(Boolean(display), filter !== 'all')]));
    $('activity-total').textContent = !matches.length ? '' : matches.length === 1 ? t('1 entry') : t('{count} entries', { count: matches.length });
    $('waiting-count').textContent = waiting ? String(waiting) : '';
    $('waiting-count').hidden = !waiting;
    if (focus) {
      const target = Array.from($(`${view === 'overview' ? 'recent' : 'full'}-list`).querySelectorAll('[data-row]'))
        .find(node => node.dataset.row === focus);
      target?.focus({ preventScroll: true });
    } else if (activeId === 'claude-limits') $('claude-limits')?.focus({ preventScroll: true });
    $('content').scrollTop = position;
    if (details.open) {
      const row = rows.find(row => row.id === detailId);
      if (row) updateDetail(row);
    }
  }

  $('pin').setAttribute('aria-pressed', String(state.preferences.pinned));
  $('discreet').setAttribute('aria-pressed', String(discreet));
  $('discreet').title = t(discreet ? 'Exit discreet mode' : 'Discreet mode');
  $('discreet').setAttribute('aria-label', $('discreet').title);
  $('taskbar').setAttribute('aria-pressed', String(taskbar));
  $('demo-banner').hidden = !demo;
  $('demo-toggle').textContent = t(demo ? 'Back to monitor' : 'View demo');
  const dot = $('connection-dot');
  const status = $('status-text');
  dot.className = `status-dot${demo ? ' demo' : state.problem ? ' warn' : display ? '' : ' off'}`;
  status.textContent = demo ? t('Demo active') : state.problem ? t('Reading temporarily unavailable')
    : display ? monitoringText() : t('Reading local sessions…');
  status.title = state.snapshot ? t('Last read at {time}', { time: hour.format(state.snapshot.at) }) : '';
  renderSettings();
}

// Sessions read from WSL distros are named, so it is clear where each number comes from.
function wslLabels() {
  return (state.snapshot?.sources || []).filter(source => source.id !== 'local').map(source => source.label);
}

function monitoringText() {
  const sources = state.snapshot?.sources || [];
  if (!sources.some(source => source.id !== 'local')) return t('Monitoring local sessions');
  return t('Monitoring {places}', { places: sources.map(source => placeLabel(source.label)).join(' + ') });
}

// The app names its own computer in English; distro and folder names stay as they are.
function placeLabel(label) {
  return label === 'This computer' ? t(label) : label;
}

function targetText(provider) {
  const label = state.integrationStatus.targets?.[provider];
  return label && wslLabels().length ? ` ${t('Installed in: {target}.', { target: placeLabel(label) })}` : '';
}

function renderSettings() {
  // Assigned only on change, so a periodic render does not disturb an open list.
  if ($('language').value !== language) $('language').value = language;
  for (const toggle of document.querySelectorAll('[data-preference]')) {
    toggle.checked = state.preferences[toggle.dataset.preference];
  }
  const selected = carouselCards();
  for (const toggle of document.querySelectorAll('[data-card]')) {
    toggle.checked = selected.includes(toggle.dataset.card);
    // The carousel always keeps at least one card.
    toggle.disabled = toggle.checked && selected.length === 1;
  }
  for (const button of document.querySelectorAll('[data-provider]')) {
    button.disabled = integrationBusy || !state.integrationStatus.supported;
    button.textContent = t(state.integrationStatus[button.dataset.provider] ? 'Disable' : 'Enable');
  }
  $('claude-integration-text').textContent = t(state.integrationStatus.claude
    ? 'Status line connected. Quotas appear after a reply in the terminal on supported plans.'
    : 'Uses the Claude Code status line and keeps your current one.') + targetText('claude');
  $('codex-integration-text').textContent = t(state.integrationStatus.codex
    ? 'Review and trust the Pulso hook with /hooks in the terminal, or under Settings → Hooks in Codex.'
    : 'Get an alert when Codex asks for permission.') + targetText('codex');
}

function isDiscreet() {
  return discreetPending ?? Boolean(state.preferences.discreet);
}

function isTaskbar() {
  return taskbarPending ?? Boolean(state.preferences.taskbar);
}

function carouselCards() {
  const cards = (state.preferences.discreetCards || []).filter(id => id in agents);
  return cards.length ? cards : Object.keys(agents);
}

// Discreet mode shows one consumption card at a time and rotates through the selected ones.
function renderCarousel() {
  const cards = Array.from($('providers').children);
  const dots = $('carousel-dots');
  const active = isDiscreet() && cards.length > 1;
  if (slide >= cards.length) slide = 0;
  cards.forEach((card, index) => card.classList.toggle('active', !isDiscreet() || index === slide));
  dots.hidden = !active;
  dots.replaceChildren(...(active ? cards.map((card, index) => {
    const dot = element('button', 'carousel-dot');
    dot.type = 'button';
    const name = card.querySelector('h3')?.textContent || '';
    dot.setAttribute('aria-label', t('Show {name}', { name }));
    dot.title = name;
    dot.setAttribute('aria-pressed', String(index === slide));
    dot.addEventListener('click', () => { showSlide(index); restartCarousel(); });
    return dot;
  }) : []));
  // A redraw keeps the running timer, or the card would never change while the numbers do.
  if (!carouselTimer || !carouselRuns()) restartCarousel();
}

function showSlide(index) {
  const cards = Array.from($('providers').children);
  if (!cards.length) return;
  slide = (index + cards.length) % cards.length;
  cards.forEach((card, position) => card.classList.toggle('active', position === slide));
  Array.from($('carousel-dots').children).forEach((dot, position) => dot.setAttribute('aria-pressed', String(position === slide)));
}

function carouselRuns() {
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  return isDiscreet() && !reduced && !carouselPaused && $('providers').children.length > 1;
}

function restartCarousel() {
  clearInterval(carouselTimer);
  carouselTimer = null;
  if (carouselRuns()) carouselTimer = setInterval(() => showSlide(slide + 1), ROTATE_MS);
}

async function setDiscreet(on) {
  discreetPending = on;
  if (on) {
    if (settings.open) settings.close();
    if (details.open) details.close();
    setView('overview');
  } else render();
  try { await api.preference('discreet', on); } catch {
    discreetPending = null;
    render();
    return;
  }
  discreetPending = null;
  render();
}

async function setTaskbar(on) {
  taskbarPending = on;
  if (on) {
    if (settings.open) settings.close();
    if (details.open) details.close();
  }
  render();
  try { await api.preference('taskbar', on); } catch {
    taskbarPending = null;
    render();
    return;
  }
  taskbarPending = null;
  render();
}

// The strip slides only along the taskbar; the app clamps it to the monitor and saves where it was dropped.
function startDrag(event) {
  if (event.button !== 0 || event.target.closest('button')) return;
  event.preventDefault();
  $('bar').setPointerCapture(event.pointerId);
  // The capture retargets later events to the strip, so the clicked agent is noted now.
  const provider = event.target.closest('.bar-item')?.dataset.agent;
  drag = { id: event.pointerId, provider, start: event.screenX, x: event.screenX, pending: 0, frame: 0, moved: false };
  document.body.classList.add('dragging');
}

function moveDrag(event) {
  if (!drag || event.pointerId !== drag.id) return;
  drag.pending += event.screenX - drag.x;
  drag.x = event.screenX;
  if (!drag.moved) {
    if (Math.abs(event.screenX - drag.start) < DRAG_THRESHOLD) return;
    drag.moved = true;
    dismissPopup();
  }
  if (drag.frame) return;
  drag.frame = requestAnimationFrame(() => {
    if (!drag) return;
    const dx = drag.pending;
    drag.pending = 0;
    drag.frame = 0;
    if (dx) api.moveBar(dx, false).catch(() => {});
  });
}

function endDrag(event) {
  if (!drag || event.pointerId !== drag.id) return;
  if (drag.frame) cancelAnimationFrame(drag.frame);
  const { pending, moved, provider } = drag;
  drag = null;
  document.body.classList.remove('dragging');
  if (moved) api.moveBar(pending, true).catch(() => {});
  else if (provider && event.type === 'pointerup') togglePopup(provider);
}

function setView(next, focus = false) {
  view = next;
  for (const id of ['overview', 'activity']) {
    const tab = $(`${id}-tab`);
    tab.setAttribute('aria-selected', String(id === next));
    tab.tabIndex = id === next ? 0 : -1;
    $(id).hidden = id !== next;
  }
  if (focus) $(`${next}-tab`).focus();
  $('content').scrollTop = 0;
  render();
}

function connectorNotice() {
  $('settings-error').hidden = state.integrationStatus.supported;
  if (!state.integrationStatus.supported) $('settings-error').textContent = t('Connector not available in this package.');
}

function openSettings() {
  connectorNotice();
  if (!settings.open) settings.showModal();
}

function sampleData() {
  const now = Date.now();
  const sampleWindows = (short, weekly, minutes, days) => [
    { key: 'short', percent: short, minutes: 300, resetsAt: now + minutes * 60_000 },
    { key: 'weekly', percent: weekly, minutes: 10080, resetsAt: now + days * 86_400_000 },
  ];
  return {
    providers: [
      { id: 'claude', name: 'Claude Code', found: true, tokens: 148200, model: 'claude-opus-5-5', windows: sampleWindows(42, 68, 89, 3) },
      { id: 'codex', name: 'Codex', found: true, tokens: 92600, model: 'gpt-5-codex', windows: sampleWindows(27, 54, 142, 5) },
      { id: 'gemini', name: 'Gemini', found: true, tokens: 61300, model: 'gemini-2.5-pro', windows: [] },
    ],
    rows: [
      { id: 'sample-wait', provider: 'claude', kind: 'waiting', reason: 'approval', project: t('admin-panel'), at: now - 2 * 60_000,
        message: t('Can I apply the migration to the local database to test the new screen?') },
      { id: 'sample-done', provider: 'codex', kind: 'done', project: t('orders-api'), at: now - 8 * 60_000,
        message: t('I fixed the order sorting and all 12 tests passed.') },
      { id: 'sample-work', provider: 'claude', kind: 'working', project: t('catalog'), at: now - 14 * 60_000,
        message: t('Checking the filters that depend on stock availability.') },
      { id: 'sample-done-2', provider: 'claude', kind: 'done', project: t('reports'), at: now - 38 * 60_000,
        message: t('The report now exports dates and totals in the expected format.') },
    ],
  };
}

function toggleDemo() {
  demo = demo ? null : sampleData();
  if (settings.open) settings.close();
  setView('overview');
}

function receive(next) {
  if (!next) return;
  Object.assign(state, next);
  applyLanguage(state.preferences.language);
  render();
  if (setup.open) renderSetup();
  // First launch: the assistant opens once, in the full window only.
  if (!setupOffered && state.preferences.setupDone === false && !isDiscreet() && !isTaskbar()) {
    setupOffered = true;
    openSetup();
  }
}

function preferenceError(error) {
  if (isDiscreet() || isTaskbar()) return render();
  openSettings();
  const detail = typeof error === 'string' ? error : error?.message;
  $('settings-error').textContent = translateError(detail || 'Pulso could not save the preference.');
  $('settings-error').hidden = false;
  renderSettings();
}

$('settings-open').addEventListener('click', openSettings);
$('activity-open').addEventListener('click', () => setView('activity', true));
$('overview-tab').addEventListener('click', () => setView('overview'));
$('activity-tab').addEventListener('click', () => setView('activity'));
$('demo-toggle').addEventListener('click', toggleDemo);
$('demo-stop').addEventListener('click', toggleDemo);
$('pin').addEventListener('click', () => api.preference('pinned', !state.preferences.pinned).catch(preferenceError));
$('discreet').addEventListener('click', () => setDiscreet(!isDiscreet()));
$('taskbar').addEventListener('click', () => setTaskbar(!isTaskbar()));
$('bar-exit').addEventListener('click', () => setTaskbar(false));
$('bar').addEventListener('dblclick', event => { if (!event.target.closest('button')) setTaskbar(false); });
$('bar').addEventListener('pointerdown', startDrag);
$('bar').addEventListener('pointermove', moveDrag);
$('bar').addEventListener('pointerup', endDrag);
$('bar').addEventListener('pointercancel', endDrag);
// The strip never takes the focus, so the details close when the pointer leaves instead of on blur or Escape.
document.documentElement.addEventListener('mouseleave', () => {
  clearTimeout(popupTimer);
  if (popup) popupTimer = setTimeout(dismissPopup, POPUP_LINGER_MS);
});
document.documentElement.addEventListener('mouseenter', () => clearTimeout(popupTimer));
$('minimize').addEventListener('click', () => api.minimize());
$('close').addEventListener('click', () => api.quit());
$('providers').addEventListener('mouseenter', () => { carouselPaused = true; restartCarousel(); });
$('providers').addEventListener('mouseleave', () => { carouselPaused = false; restartCarousel(); });
$('quit').addEventListener('click', () => api.quit());
$('refresh').addEventListener('click', async event => {
  const button = event.currentTarget;
  button.classList.add('running');
  button.disabled = true;
  try { receive(await api.refresh()); } finally {
    button.disabled = false;
    button.classList.remove('running');
  }
});

document.querySelector('.tabs').addEventListener('keydown', event => {
  if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
  event.preventDefault();
  const next = event.key === 'Home' ? 'overview' : event.key === 'End' ? 'activity' : view === 'overview' ? 'activity' : 'overview';
  setView(next, true);
});

for (const button of document.querySelectorAll('[data-filter]')) {
  button.addEventListener('click', () => {
    filter = button.dataset.filter;
    for (const item of document.querySelectorAll('[data-filter]')) item.setAttribute('aria-pressed', String(item === button));
    $('content').scrollTop = 0;
    render();
  });
}

for (const dialog of [settings, details, setup]) {
  dialog.querySelector('.dialog-close').addEventListener('click', () => dialog.close());
}

for (const toggle of document.querySelectorAll('[data-preference]')) {
  toggle.addEventListener('change', () => api.preference(toggle.dataset.preference, toggle.checked).catch(preferenceError));
}

$('language').addEventListener('change', event => api.preference('language', event.target.value).catch(preferenceError));

for (const toggle of document.querySelectorAll('[data-card]')) {
  toggle.addEventListener('change', () => {
    const chosen = Array.from(document.querySelectorAll('[data-card]')).filter(item => item.checked).map(item => item.dataset.card);
    if (!chosen.length) return renderSettings();
    state.preferences.discreetCards = chosen;
    render();
    api.preference('discreetCards', chosen).catch(preferenceError);
  });
}

for (const button of document.querySelectorAll('[data-provider]')) {
  button.addEventListener('click', async () => {
    const provider = button.dataset.provider;
    integrationBusy = true;
    $('settings-error').hidden = true;
    renderSettings();
    try {
      const next = await api.integrate(provider, !state.integrationStatus[provider]);
      if (next?.error) {
        $('settings-error').textContent = translateError(next.error);
        $('settings-error').hidden = false;
      } else receive(next);
    } finally {
      integrationBusy = false;
      renderSettings();
    }
  });
}

/* Setup assistant: finds the agents, wakes WSL on request, adds folders and turns on the Claude quota. */

const statusText = {
  found: '{name} found',
  installed: '{name} installed, not used yet',
  missing: '{name} not found',
};
const statusIcons = { found: 'check', installed: 'clock', missing: 'close' };

function agentDetail(agent, none) {
  if (none) return '';
  if (agent.status === 'found') return t('Sessions in: {places}.', { places: agent.places.map(placeLabel).join(', ') });
  if (agent.status === 'installed') return t('Installed: open it once and come back. It shows up on its own after the first conversation.');
  return t('If you use it, try “Search another folder…”.');
}

function setupError(message) {
  $('setup-error').textContent = message ? translateError(message) : '';
  $('setup-error').hidden = !message;
  if (message) $('setup-error').scrollIntoView({ block: 'nearest' });
}

function setupReceive(result) {
  if (!result || result.cancelled) return;
  if (result.error) return setupError(result.error);
  setupError('');
  setupScan = result;
  api.state().then(receive);
  renderSetup();
}

async function setupCall(action, after) {
  if (setupBusy) return;
  setupBusy = true;
  renderSetup();
  try {
    setupReceive(await action());
  } catch (error) {
    setupError(typeof error === 'string' ? error : error?.message || 'Something went wrong. Try again.');
  } finally {
    setupBusy = false;
    if (after) after();
    renderSetup();
  }
}

function searchAgain() {
  setupScan = null;
  setupError('');
  setupCall(() => api.scan());
}

function renderSetup() {
  // Redrawn only on change, so a periodic update does not take the focus from a button in the lists.
  const signature = JSON.stringify([language, setupScan, setupBusy, integrationBusy, state.integrationStatus.supported,
    state.integrationStatus.claude]);
  if (signature === lastSetup) return;
  lastSetup = signature;
  const searching = !setupScan;
  $('setup-searching').hidden = !searching;
  $('setup-results').hidden = searching;
  $('setup-again').disabled = setupBusy;
  $('setup-pick').disabled = setupBusy;
  if (searching) return;
  const { scan, folders } = setupScan;

  const none = scan.agents.every(agent => agent.status === 'missing');
  $('setup-agents').replaceChildren(...scan.agents.map(agent => {
    const row = element('li', `setup-agent ${agent.status}`);
    const mark = element('span', 'setup-mark');
    mark.append(icon(statusIcons[agent.status]));
    const text = element('div');
    text.append(element('strong', '', t(statusText[agent.status], { name: agent.name })), ...(none ? [] : [element('small', '', agentDetail(agent))]));
    row.append(mark, text);
    return row;
  }));
  $('setup-none').hidden = !none;

  $('setup-stopped').replaceChildren(...scan.stopped.map(distro => {
    const box = element('div', 'setup-stopped');
    const text = element('div');
    text.append(element('strong', '', t('{distro} is not running', { distro })),
      element('p', '', t('Your AI tools may be in there. Pulso tracks WSL while it is running.')));
    const button = element('button', 'button', t(setupBusy ? 'Starting…' : 'Start and search'));
    button.disabled = setupBusy;
    button.addEventListener('click', () => setupCall(() => api.wakeDistro(distro)));
    box.append(text, button);
    return box;
  }));

  $('setup-folders').replaceChildren(...folders.map(folder => {
    const row = element('li', 'setup-folder');
    const text = element('div');
    text.append(element('strong', '', folder.label), element('small', '', folder.ok ? folder.path : t('{path} (no sessions right now)', { path: folder.path })));
    const remove = element('button', 'icon-button');
    remove.setAttribute('aria-label', t('Stop tracking {name}', { name: folder.label }));
    remove.title = t('Remove');
    remove.disabled = setupBusy;
    remove.append(icon('close'));
    remove.addEventListener('click', () => setupCall(() => api.removeFolder(folder.path)));
    row.append(text, remove);
    return row;
  }));

  const claude = scan.agents.find(agent => agent.id === 'claude');
  const quota = $('setup-quota');
  quota.hidden = !state.integrationStatus.supported || claude?.status === 'missing';
  const on = Boolean(state.integrationStatus.claude);
  $('setup-quota-button').textContent = t(on ? 'On' : 'Show how much Claude quota you have left');
  $('setup-quota-button').disabled = on || setupBusy || integrationBusy;
  $('setup-quota-text').textContent = t(on
    ? 'Ready. The quota appears after the next Claude Code reply, on plans that have one.'
    : 'Pulso reads your quota through the Claude Code status line. Your current status line keeps showing.');
}

function openSetup() {
  if (settings.open) settings.close();
  if (!setup.open) setup.showModal();
  searchAgain();
}

function finishSetup() {
  if (state.preferences.setupDone !== true) {
    state.preferences.setupDone = true;
    api.preference('setupDone', true).catch(() => {});
  }
}

$('setup-open').addEventListener('click', openSetup);
$('setup-again').addEventListener('click', searchAgain);
$('setup-pick').addEventListener('click', () => setupCall(() => api.pickFolder()));
$('setup-done').addEventListener('click', () => setup.close());
// Closing the assistant in any way counts as done: it can be reopened from Preferences.
setup.addEventListener('close', finishSetup);
$('setup-quota-button').addEventListener('click', async () => {
  integrationBusy = true;
  setupError('');
  renderSetup();
  try {
    const next = await api.integrate('claude', true);
    if (next?.error) setupError(next.error);
    else receive(next);
  } catch (error) {
    setupError(typeof error === 'string' ? error : error?.message);
  } finally {
    integrationBusy = false;
    renderSetup();
    renderSettings();
  }
});

applyLanguage(state.preferences.language);
api.subscribe(receive);
api.state().then(receive);
render();
