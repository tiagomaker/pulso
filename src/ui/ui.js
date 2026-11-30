'use strict';

const $ = id => document.getElementById(id);
const api = window.pulso;
const agents = { claude: 'Claude Code', codex: 'Codex', gemini: 'Gemini' };
const providerIcons = { claude: 'claude', codex: 'terminal', gemini: 'sparkle' };
const ROTATE_MS = 6000;
const compact = new Intl.NumberFormat('pt-BR', { notation: 'compact', maximumFractionDigits: 1 });
const exact = new Intl.NumberFormat('pt-BR');
const hour = new Intl.DateTimeFormat('pt-BR', { hour: '2-digit', minute: '2-digit' });
const date = new Intl.DateTimeFormat('pt-BR', { day: '2-digit', month: '2-digit' });
const fullDate = new Intl.DateTimeFormat('pt-BR', { dateStyle: 'medium', timeStyle: 'short' });
const state = { snapshot: null, preferences: { pinned: true, notifications: true, private: false, discreet: false, taskbar: false, autostart: false,
    discreetCards: Object.keys(agents) },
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
let setupScan = null;
let setupBusy = false;
let setupOffered = false;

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

function labelFor(row) {
  if (row.kind === 'waiting') return { approval: 'Aguardando aprovação', input: 'Aguardando resposta' }[row.reason] || 'Aguardando você';
  return { done: 'Resposta concluída', working: 'Em andamento', error: 'Erro na sessão', stopped: 'Sessão interrompida' }[row.kind];
}

function descriptionFor(row) {
  if (row.kind === 'waiting') return row.reason === 'approval' ? 'Abra a sessão no agente para revisar o pedido.' : 'Abra a sessão no agente para responder.';
  return { working: 'O agente está executando a tarefa.', done: 'O agente terminou de responder.',
    error: 'Confira os detalhes na sessão do agente.', stopped: 'A execução foi interrompida.' }[row.kind];
}

function relativeTime(at) {
  const elapsed = Math.max(0, Date.now() - at);
  if (elapsed < 60_000) return 'agora';
  if (elapsed < 3_600_000) return `${Math.floor(elapsed / 60_000)} min`;
  if (elapsed < 86_400_000) return `${Math.floor(elapsed / 3_600_000)} h`;
  return date.format(at);
}

function quotaLabel(key, value) {
  if (key === 'spend') return 'Gastos';
  const minutes = value?.minutes ?? (key === 'short' ? 300 : 10080);
  if (minutes >= 1440 && minutes % 1440 === 0) return `${minutes / 1440} dias`;
  if (minutes >= 60 && minutes % 60 === 0) return `${minutes / 60} h`;
  return `${minutes} min`;
}

function quotaLine(key, quota) {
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
  progress.setAttribute('aria-label', `${title} de limite consumido`);
  if (!known) progress.setAttribute('aria-hidden', 'true');

  header.append(element('span', '', title), element('span', '', known ? `${exact.format(Math.round(quota.percent))}%` : '—'));
  let reset = '\u00a0';
  if (quota?.stale) reset = 'Aguardando dados';
  else if (quota?.resetsAt) {
    const text = date.format(quota.resetsAt) === date.format(new Date()) ? hour.format(quota.resetsAt) : date.format(quota.resetsAt);
    reset = `Reinício ${text}`;
    line.title = `Reinício em ${fullDate.format(quota.resetsAt)}`;
  }
  line.append(header, progress, element('span', 'reset-label', reset));
  return line;
}

function providerCard(provider) {
  const card = element('article', `provider-card ${provider.id}`);
  const heading = element('div', 'provider-head');
  const badge = element('span', 'provider-icon');
  badge.append(icon(providerIcons[provider.id] || 'terminal'));
  heading.append(badge, element('h3', '', provider.name));

  const total = element('div', 'provider-total');
  const amount = element('strong', 'token-number');
  const parts = provider.found ? compact.formatToParts(provider.tokens) : [{ type: 'integer', value: '—' }];
  for (const part of parts) {
    amount.append(part.type === 'compact' ? element('small', '', part.value) : document.createTextNode(part.value));
  }
  if (provider.found) amount.title = `${exact.format(provider.tokens)} tokens locais registrados hoje`;
  const label = provider.partial ? 'Tokens de hoje · parcial' : provider.found ? 'Tokens de hoje' : 'Sem sessões locais';
  total.append(amount, element('span', 'token-label', label));

  const quota = element('div', 'quota');
  const windows = new Map(provider.windows.map(window => [window.key, window]));
  for (const key of ['short', 'weekly', 'spend']) {
    if (key !== 'spend' || windows.has(key)) quota.append(quotaLine(key, windows.get(key)));
  }
  card.append(heading, total, quota);
  if (!provider.windows.length) {
    if (provider.id === 'claude' && !state.integrationStatus.claude) {
      const link = element('button', 'text-button', 'Configurar limites');
      link.id = 'claude-limits';
      link.addEventListener('click', openSettings);
      card.append(link);
    } else if (provider.id === 'gemini') {
      const message = element('small', 'reset-label', 'Sem limites informados');
      message.title = 'O Gemini CLI não registra cotas nos arquivos locais.';
      card.append(message);
    } else {
      const message = element('small', 'reset-label', 'Limites aguardam uso');
      message.title = 'As cotas aparecem após uma resposta em uma sessão com um plano que fornece limites.';
      card.append(message);
    }
  }
  return card;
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
  const tokens = provider.found ? `${compact.format(provider.tokens)} tokens hoje` : 'Sem sessões hoje';
  const tips = [provider.name, tokens];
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
    lines.append(element('strong', '', provider.found ? compact.format(provider.tokens) : '—'), element('span', 'bar-key', 'tokens hoje'));
  }
  item.title = tips.join('\n');
  item.append(badge, lines);
  return item;
}

function renderBar(providers) {
  const cards = providers.filter(provider => carouselCards().includes(provider.id));
  const signature = JSON.stringify(cards);
  if (signature === lastBar) return;
  lastBar = signature;
  $('bar-items').replaceChildren(...cards.map(barItem));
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
    const text = state.problem ? 'A leitura das sessões será retomada em instantes.' : 'Lendo sessões locais…';
    group.append(element('p', '', text));
    return group;
  }
  group.append(element('p', '', filtered ? 'Nenhuma sessão neste estado.' : 'Abra o Claude Code, o Codex ou o Gemini CLI para acompanhar uma sessão aqui.'));
  if (!filtered && !demo) {
    const button = element('button', 'text-button', 'Ver demonstração');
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
  const signature = JSON.stringify([view, filter, Boolean(demo), Boolean(display), state.problem, state.integrationStatus.claude,
    Math.floor(now / 60_000), discreet, cards, rows]);
  const taskbar = isTaskbar();
  document.body.classList.toggle('discreet', discreet);
  document.body.classList.toggle('taskbar', taskbar);
  if (taskbar) renderBar(providers);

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
    $('activity-total').textContent = matches.length ? `${matches.length} ${matches.length === 1 ? 'registro' : 'registros'}` : '';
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
  $('discreet').title = discreet ? 'Sair do modo discreto' : 'Modo discreto';
  $('discreet').setAttribute('aria-label', $('discreet').title);
  $('taskbar').setAttribute('aria-pressed', String(taskbar));
  $('demo-banner').hidden = !demo;
  $('demo-toggle').textContent = demo ? 'Voltar ao monitor' : 'Ver demonstração';
  const dot = $('connection-dot');
  const status = $('status-text');
  dot.className = `status-dot${demo ? ' demo' : state.problem ? ' warn' : display ? '' : ' off'}`;
  status.textContent = demo ? 'Demonstração ativa' : state.problem ? 'Leitura temporariamente indisponível'
    : display ? monitoringText() : 'Lendo sessões locais…';
  status.title = state.snapshot ? `Última leitura às ${hour.format(state.snapshot.at)}` : '';
  renderSettings();
}

// Sessions read from WSL distros are named, so it is clear where each number comes from.
function wslLabels() {
  return (state.snapshot?.sources || []).filter(source => source.id !== 'local').map(source => source.label);
}

function monitoringText() {
  const labels = wslLabels();
  return labels.length ? `Monitorando ${['Windows', ...labels].join(' + ')}` : 'Monitorando sessões locais';
}

function targetText(provider) {
  const label = state.integrationStatus.targets?.[provider];
  return label && wslLabels().length ? ` Instalação em: ${label}.` : '';
}

function renderSettings() {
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
    button.textContent = state.integrationStatus[button.dataset.provider] ? 'Desativar' : 'Ativar';
  }
  $('claude-integration-text').textContent = (state.integrationStatus.claude
    ? 'Linha de status conectada. As cotas aparecem após uma resposta no terminal em planos compatíveis.'
    : 'Usa a linha de status do Claude Code e mantém a sua linha atual.') + targetText('claude');
  $('codex-integration-text').textContent = (state.integrationStatus.codex
    ? 'Revise e confie no hook do Pulso em /hooks no terminal, ou em Configurações → Hooks no Codex.'
    : 'Receba um aviso quando o Codex pedir permissão.') + targetText('codex');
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
    dot.setAttribute('aria-label', `Mostrar ${name}`);
    dot.title = name;
    dot.setAttribute('aria-pressed', String(index === slide));
    dot.addEventListener('click', () => { showSlide(index); restartCarousel(); });
    return dot;
  }) : []));
  restartCarousel();
}

function showSlide(index) {
  const cards = Array.from($('providers').children);
  if (!cards.length) return;
  slide = (index + cards.length) % cards.length;
  cards.forEach((card, position) => card.classList.toggle('active', position === slide));
  Array.from($('carousel-dots').children).forEach((dot, position) => dot.setAttribute('aria-pressed', String(position === slide)));
}

function restartCarousel() {
  clearInterval(carouselTimer);
  carouselTimer = null;
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  if (!isDiscreet() || reduced || carouselPaused || $('providers').children.length < 2) return;
  carouselTimer = setInterval(() => showSlide(slide + 1), ROTATE_MS);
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
  drag = { id: event.pointerId, x: event.screenX, pending: 0, frame: 0, moved: false };
  document.body.classList.add('dragging');
}

function moveDrag(event) {
  if (!drag || event.pointerId !== drag.id) return;
  drag.pending += event.screenX - drag.x;
  drag.x = event.screenX;
  if (Math.abs(drag.pending) >= 1) drag.moved = true;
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
  const { pending, moved } = drag;
  drag = null;
  document.body.classList.remove('dragging');
  if (moved) api.moveBar(pending, true).catch(() => {});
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

function openSettings() {
  $('settings-error').hidden = state.integrationStatus.supported;
  if (!state.integrationStatus.supported) $('settings-error').textContent = 'Conector indisponível neste pacote.';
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
      { id: 'claude', name: 'Claude Code', found: true, tokens: 148200, windows: sampleWindows(42, 68, 89, 3) },
      { id: 'codex', name: 'Codex', found: true, tokens: 92600, windows: sampleWindows(27, 54, 142, 5) },
      { id: 'gemini', name: 'Gemini', found: true, tokens: 61300, windows: [] },
    ],
    rows: [
      { id: 'sample-wait', provider: 'claude', kind: 'waiting', reason: 'approval', project: 'painel-admin', at: now - 2 * 60_000,
        message: 'Posso aplicar a migração no banco local para testar a nova tela?' },
      { id: 'sample-done', provider: 'codex', kind: 'done', project: 'api-pedidos', at: now - 8 * 60_000,
        message: 'Corrigi a ordenação dos pedidos e os 12 testes passaram.' },
      { id: 'sample-work', provider: 'claude', kind: 'working', project: 'catálogo', at: now - 14 * 60_000,
        message: 'Verificando os filtros que dependem da disponibilidade do estoque.' },
      { id: 'sample-done-2', provider: 'claude', kind: 'done', project: 'relatórios', at: now - 38 * 60_000,
        message: 'O relatório já exporta datas e totais no formato brasileiro.' },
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
  $('settings-error').textContent = detail || 'O Pulso não conseguiu salvar a preferência.';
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
        $('settings-error').textContent = next.error;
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
  found: agent => `${agent.name} encontrado`,
  installed: agent => `${agent.name} instalado, ainda sem uso`,
  missing: agent => `${agent.name} não encontrado`,
};
const statusIcons = { found: 'check', installed: 'clock', missing: 'close' };

function agentDetail(agent, none) {
  if (none) return '';
  if (agent.status === 'found') return `Conversas em: ${agent.places.join(', ')}.`;
  if (agent.status === 'installed') return 'Instalado: abra uma vez e volte aqui. Ele aparece sozinho depois da primeira conversa.';
  return 'Se você usa, tente “Procurar em outra pasta…”.';
}

function setupError(message) {
  $('setup-error').textContent = message || '';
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
    setupError(typeof error === 'string' ? error : error?.message || 'Algo deu errado. Tente de novo.');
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
    text.append(element('strong', '', statusText[agent.status](agent)), ...(none ? [] : [element('small', '', agentDetail(agent))]));
    row.append(mark, text);
    return row;
  }));
  $('setup-none').hidden = !none;

  $('setup-stopped').replaceChildren(...scan.stopped.map(distro => {
    const box = element('div', 'setup-stopped');
    const text = element('div');
    text.append(element('strong', '', `${distro} está desligado`),
      element('p', '', 'Suas IAs podem estar lá. O Pulso acompanha o WSL enquanto ele estiver ligado.'));
    const button = element('button', 'button', setupBusy ? 'Ligando…' : 'Ligar e procurar');
    button.disabled = setupBusy;
    button.addEventListener('click', () => setupCall(() => api.wakeDistro(distro)));
    box.append(text, button);
    return box;
  }));

  $('setup-folders').replaceChildren(...folders.map(folder => {
    const row = element('li', 'setup-folder');
    const text = element('div');
    text.append(element('strong', '', folder.label), element('small', '', folder.ok ? folder.path : `${folder.path} (sem conversas agora)`));
    const remove = element('button', 'icon-button');
    remove.setAttribute('aria-label', `Parar de acompanhar ${folder.label}`);
    remove.title = 'Remover';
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
  $('setup-quota-button').textContent = on ? 'Ligado' : 'Mostrar quanto falta da sua cota do Claude';
  $('setup-quota-button').disabled = on || setupBusy || integrationBusy;
  $('setup-quota-text').textContent = on
    ? 'Pronto. A cota aparece depois da próxima resposta do Claude Code, nos planos que têm cota.'
    : 'O Pulso lê a cota pela linha de status do Claude Code. A sua linha atual continua aparecendo.';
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
// Closing the assistant in any way counts as done: it can be reopened from Preferências.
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

api.subscribe(receive);
api.state().then(receive);
render();
