'use strict';

// Interface translations. The English text is the key, so English needs no table and a missing
// translation falls back to it. Session messages, project names and paths are never translated.
(() => {
  const LANGUAGES = ['en', 'pt-BR'];

  const tables = {
    'pt-BR': {
      // Window and titlebar
      'Pulso on the taskbar': 'Pulso na barra de tarefas',
      'Click for details · drag to move · double-click to open Pulso': 'Clique para ver detalhes · arraste para mover · duplo clique abre o Pulso',
      'Open Pulso': 'Abrir o Pulso',
      'Agent monitor': 'Monitor de agentes',
      'Preferences': 'Preferências',
      'Always on top': 'Sempre no topo',
      'Discreet mode': 'Modo discreto',
      'Exit discreet mode': 'Sair do modo discreto',
      'Taskbar mode': 'Modo barra de tarefas',
      'Minimize': 'Minimizar',
      'Quit Pulso': 'Sair do Pulso',
      'Close Pulso': 'Fechar o Pulso',
      'Views': 'Telas',
      'Pulso panel': 'Painel do Pulso',
      'Overview': 'Visão geral',
      'Activity': 'Atividade',

      // Overview and activity
      'Usage': 'Consumo',
      'Today': 'Hoje',
      'Usage by agent': 'Uso por agente',
      'Choose agent': 'Escolher agente',
      'Demo data': 'Dados de demonstração',
      'Back to monitor': 'Voltar ao monitor',
      'Recent activity': 'Atividade recente',
      'See all': 'Ver tudo',
      'Filter by status': 'Filtrar por estado',
      'All': 'Todas',
      'Waiting': 'Aguardando',
      'In progress': 'Em andamento',
      'Completed': 'Concluídas',
      'Reading local sessions…': 'Lendo sessões locais…',
      'Refresh data': 'Atualizar dados',
      '1 entry': '1 registro',
      '{count} entries': '{count} registros',
      'Demo active': 'Demonstração ativa',
      'Reading temporarily unavailable': 'Leitura temporariamente indisponível',
      'Last read at {time}': 'Última leitura às {time}',
      'View demo': 'Ver demonstração',
      'Session reading will resume shortly.': 'A leitura das sessões será retomada em instantes.',
      'No sessions with this status.': 'Nenhuma sessão neste estado.',
      'Open Claude Code, Codex or Gemini CLI to follow a session here.': 'Abra o Claude Code, o Codex ou o Gemini CLI para acompanhar uma sessão aqui.',

      // Sessions
      'Waiting for approval': 'Aguardando aprovação',
      'Waiting for a reply': 'Aguardando resposta',
      'Waiting for you': 'Aguardando você',
      'Response complete': 'Resposta concluída',
      'Session error': 'Erro na sessão',
      'Session interrupted': 'Sessão interrompida',
      'Open the session in the agent to review the request.': 'Abra a sessão no agente para revisar o pedido.',
      'Open the session in the agent to reply.': 'Abra a sessão no agente para responder.',
      'The agent is working on the task.': 'O agente está executando a tarefa.',
      'The agent finished responding.': 'O agente terminou de responder.',
      'Check the details in the agent session.': 'Confira os detalhes na sessão do agente.',
      'The run was interrupted.': 'A execução foi interrompida.',
      'Session': 'Sessão',
      'Close details': 'Fechar detalhes',
      'Close': 'Fechar',
      'now': 'agora',

      // Quotas and usage cards
      'Spend': 'Gastos',
      '1 day': '1 dia',
      '{count} days': '{count} dias',
      'Limit used ({title})': '{title} de limite consumido',
      'Waiting for data': 'Aguardando dados',
      'Resets {when}': 'Reinício {when}',
      'Resets on {date}': 'Reinício em {date}',
      'Resets in {duration} · {when}': 'Reinício em {duration} · {when}',
      'Model': 'Modelo',
      'Not reported': 'Não informado',
      'Hidden': 'Oculto',
      '{count} local tokens recorded today': '{count} tokens locais registrados hoje',
      'Tokens today · partial': 'Tokens de hoje · parcial',
      'Tokens today': 'Tokens de hoje',
      'No local sessions': 'Sem sessões locais',
      'Set up limits': 'Configurar limites',
      'No limits reported': 'Sem limites informados',
      'Gemini CLI does not record quotas in its local files.': 'O Gemini CLI não registra cotas nos arquivos locais.',
      'Billed per token': 'Cobrado por token',
      'Ergo runs in Codex through Amazon Bedrock, which bills per token and has no quota windows.':
        'O Ergo roda no Codex pelo Amazon Bedrock, que cobra por token e não tem janelas de cota.',
      'Ergo today': 'Ergo hoje',
      'Model not reported': 'Modelo não informado',
      'Limits appear after use': 'Limites aguardam uso',
      'Quotas appear after a reply in a session on a plan that provides limits.': 'As cotas aparecem após uma resposta em uma sessão com um plano que fornece limites.',
      '{count} tokens today': '{count} tokens hoje',
      'No sessions today': 'Sem sessões hoje',
      'tokens today': 'tokens hoje',

      // Preferences
      'Close preferences': 'Fechar preferências',
      'Language': 'Idioma',
      'System notifications': 'Notificações do sistema',
      'Alerts for requests, replies and errors': 'Avisos de pedidos, respostas e erros',
      'Hide projects': 'Ocultar projetos',
      'Hides project names and session text': 'Oculta os projetos e o texto das sessões',
      'Start at login': 'Iniciar com o sistema',
      'Opens Pulso in the tray when you sign in': 'Abre o Pulso na bandeja ao entrar no computador',
      'Discreet mode carousel': 'Carrossel do modo discreto',
      'Read from Gemini CLI logs': 'Lido dos registros do Gemini CLI',
      'Show {name}': 'Mostrar {name}',
      'Your AI tools': 'Suas IAs',
      'Setup assistant': 'Assistente de configuração',
      'Looks again for Claude Code, Codex and Gemini on this computer and in WSL.': 'Procura de novo o Claude Code, o Codex e o Gemini neste computador e no WSL.',
      'Search again': 'Procurar de novo',
      'Integrations': 'Integrações',
      'Claude Code limits': 'Limites do Claude Code',
      'Use the status line to receive the quotas your plan provides.': 'Use a linha de status para receber as cotas disponibilizadas pelo seu plano.',
      'Enable': 'Ativar',
      'Disable': 'Desativar',
      'Codex approvals': 'Aprovações do Codex',
      'Get an alert when Codex asks for permission.': 'Receba um aviso quando o Codex pedir permissão.',
      'Status line connected. Quotas appear after a reply in the terminal on supported plans.': 'Linha de status conectada. As cotas aparecem após uma resposta no terminal em planos compatíveis.',
      'Uses the Claude Code status line and keeps your current one.': 'Usa a linha de status do Claude Code e mantém a sua linha atual.',
      'Review and trust the Pulso hook with /hooks in the terminal, or under Settings → Hooks in Codex.': 'Revise e confie no hook do Pulso em /hooks no terminal, ou em Configurações → Hooks no Codex.',
      'Monitoring {places}': 'Monitorando {places}',
      'Monitoring local sessions': 'Monitorando sessões locais',
      'Installed in: {target}.': 'Instalação em: {target}.',
      'This computer': 'Este computador',
      'Connector not available in this package.': 'Conector indisponível neste pacote.',

      // Setup assistant
      'Welcome to Pulso': 'Bem-vindo ao Pulso',
      'Close assistant': 'Fechar assistente',
      'Pulso shows how much you have used your AI coding tools. First, let’s find them.': 'O Pulso mostra quanto você já usou das suas IAs de programação. Primeiro, vamos encontrá-las.',
      'Looking for your AI tools…': 'Procurando suas IAs…',
      'No AI coding tools found': 'Não encontramos nenhuma IA de programação',
      'Pulso tracks tools that work on your code: Claude Code, Codex and Gemini CLI, in the terminal or in your editor. Chats on the ChatGPT, Claude or Gemini websites do not show up here.': 'O Pulso acompanha ferramentas que trabalham no seu código: Claude Code, Codex e Gemini CLI, no terminal ou no editor. Conversas no site do ChatGPT, do Claude ou do Gemini não aparecem aqui.',
      'If you install one of them later, use “Search again”.': 'Se você instalar uma delas depois, use “Procurar de novo”.',
      'Other folders': 'Outras pastas',
      'Do you use these tools under another account, from a copy or on an external drive? Choose the `.claude`, `.codex` or `.gemini` folder, or the user folder that contains one of them.': 'Usa as IAs em outro usuário, numa cópia ou num disco externo? Escolha a pasta `.claude`, `.codex` ou `.gemini`, ou a pasta do usuário que tem uma delas.',
      'Search another folder…': 'Procurar em outra pasta…',
      'Claude quota': 'Cota do Claude',
      'Pulso reads your quota through the Claude Code status line. Your current status line keeps showing.': 'O Pulso lê a cota pela linha de status do Claude Code. A sua linha atual continua aparecendo.',
      'Show how much Claude quota you have left': 'Mostrar quanto falta da sua cota do Claude',
      'On': 'Ligado',
      'Ready. The quota appears after the next Claude Code reply, on plans that have one.': 'Pronto. A cota aparece depois da próxima resposta do Claude Code, nos planos que têm cota.',
      'Done': 'Concluir',
      '{name} found': '{name} encontrado',
      '{name} installed, not used yet': '{name} instalado, ainda sem uso',
      '{name} not found': '{name} não encontrado',
      'Sessions in: {places}.': 'Conversas em: {places}.',
      'Installed: open it once and come back. It shows up on its own after the first conversation.': 'Instalado: abra uma vez e volte aqui. Ele aparece sozinho depois da primeira conversa.',
      'If you use it, try “Search another folder…”.': 'Se você usa, tente “Procurar em outra pasta…”.',
      'Something went wrong. Try again.': 'Algo deu errado. Tente de novo.',
      '{distro} is not running': '{distro} está desligado',
      'Your AI tools may be in there. Pulso tracks WSL while it is running.': 'Suas IAs podem estar lá. O Pulso acompanha o WSL enquanto ele estiver ligado.',
      'Starting…': 'Ligando…',
      'Start and search': 'Ligar e procurar',
      '{path} (no sessions right now)': '{path} (sem conversas agora)',
      'Stop tracking {name}': 'Parar de acompanhar {name}',
      'Remove': 'Remover',

      // Demo data
      'Can I apply the migration to the local database to test the new screen?': 'Posso aplicar a migração no banco local para testar a nova tela?',
      'I fixed the order sorting and all 12 tests passed.': 'Corrigi a ordenação dos pedidos e os 12 testes passaram.',
      'Checking the filters that depend on stock availability.': 'Verificando os filtros que dependem da disponibilidade do estoque.',
      'The report now exports dates and totals in the expected format.': 'O relatório já exporta datas e totais no formato brasileiro.',
      'admin-panel': 'painel-admin',
      'orders-api': 'api-pedidos',
      'catalog': 'catálogo',
      'reports': 'relatórios',

      // Errors from the app and the core, which are written in English there
      'Pulso could not save the preference.': 'O Pulso não conseguiu salvar a preferência.',
      'Pulso could not save the preferences.': 'O Pulso não conseguiu salvar as preferências.',
      'Pulso ran into an internal error.': 'O Pulso encontrou um erro interno.',
      'Invalid setting.': 'Configuração inválida.',
      'That folder is already being tracked.': 'Essa pasta já está sendo acompanhada.',
      'That folder does not exist or cannot be opened.': 'Essa pasta não existe ou não pode ser aberta.',
      'No Claude Code, Codex or Gemini sessions were found in that folder. Choose the .claude, .codex or .gemini folder, or the user folder that contains one of them.': 'Não achamos conversas do Claude Code, do Codex ou do Gemini nessa pasta. Escolha a pasta .claude, .codex ou .gemini, ou a pasta do usuário que tem uma delas.',
      'The configuration shortcut points to a missing file.': 'O atalho para a configuração aponta para um arquivo ausente.',
      'Pulso could not read the configuration. Check the agent\'s JSON file.': 'O Pulso não conseguiu ler a configuração. Confira o arquivo JSON do agente.',
      'Unknown agent.': 'Agente desconhecido.',
      'The bridge needs to be built for this system.': 'O conector precisa ser compilado para este sistema.',
      'The current status line uses a format that Pulso cannot preserve.': 'A linha de status atual usa um formato que o Pulso não consegue preservar.',
      'The previous status line configuration is missing.': 'A configuração anterior da linha de status está ausente.',
      'The Codex hooks configuration has an invalid format.': 'A configuração de hooks do Codex tem um formato inválido.',
      'Codex has an invalid approvals configuration.': 'O Codex tem uma configuração de aprovações inválida.',
      'This agent has no integration.': 'Este agente não tem integração.',
      'The configuration changed while it was being updated. Refresh the panel and try again.': 'A configuração mudou durante a alteração. Atualize o painel e tente de novo.',
      'Pulso could not set up the bridge in WSL ({distro}).': 'O Pulso não conseguiu preparar o conector no WSL ({distro}).',
      'Could not start {distro}.': 'Não foi possível ligar o {distro}.',
      'Could not change start at login: {error}': 'Não foi possível alterar a inicialização automática: {error}',
      'the Windows registry rejected the change': 'o registro do Windows recusou a alteração',
    },
  };

  // Errors that carry a name or another error inside them.
  const patterns = [
    'Pulso could not set up the bridge in WSL ({distro}).',
    'Could not start {distro}.',
    'Could not change start at login: {error}',
  ].map(key => {
    const names = [];
    const source = key
      .replace(/[.*+?^$()|[\]\\]/g, '\\$&')
      .replace(/\{(\w+)\}/g, (_, name) => { names.push(name); return '([\\s\\S]+)'; });
    return { key, names, expression: new RegExp(`^${source}$`) };
  });

  let current = 'en';

  const known = text => Object.hasOwn(tables[current] || {}, text);

  function t(text, values = {}) {
    const found = known(text) ? tables[current][text] : text;
    return found.replace(/\{(\w+)\}/g, (match, name) => Object.hasOwn(values, name) ? String(values[name]) : match);
  }

  // Translates a message that arrives ready-made from the app. Unknown text passes through.
  function translateError(message) {
    const text = String(message ?? '');
    if (current === 'en' || known(text)) return t(text);
    for (const { key, names, expression } of patterns) {
      const match = text.match(expression);
      if (match) return t(key, Object.fromEntries(names.map((name, index) => [name, translateError(match[index + 1])])));
    }
    return text;
  }

  // Text between backticks becomes <code>, without ever parsing HTML.
  function fill(node, text) {
    if (!text.includes('`')) {
      node.textContent = text;
      return;
    }
    node.replaceChildren(...text.split('`').map((part, index) => {
      if (!(index % 2)) return document.createTextNode(part);
      const code = document.createElement('code');
      code.textContent = part;
      return code;
    }));
  }

  // Translates the marked parts of the static page. The key is the attribute value, so applying
  // another language always starts again from the English text.
  function apply(root) {
    for (const node of root.querySelectorAll('[data-i18n]')) fill(node, t(node.dataset.i18n));
    for (const node of root.querySelectorAll('[data-i18n-title]')) node.title = t(node.dataset.i18nTitle);
    for (const node of root.querySelectorAll('[data-i18n-label]')) node.setAttribute('aria-label', t(node.dataset.i18nLabel));
  }

  function setLanguage(language) {
    current = LANGUAGES.includes(language) ? language : 'en';
    return current;
  }

  const api = Object.freeze({ LANGUAGES, tables, t, translateError, setLanguage, apply });
  if (typeof window !== 'undefined') window.i18n = api;
  if (typeof module !== 'undefined') module.exports = api;
})();
