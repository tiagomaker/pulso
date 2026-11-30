# Arquitetura do Pulso

Este documento explica como o Pulso funciona por dentro: de onde vêm os dados, como eles viram os cartões e a lista de atividade, e por que cada peça existe. Ele foi escrito para quem quer contribuir, auditar o código ou só entender o que o programa faz no seu computador.

> Resumo em uma frase: o Pulso **lê**, de tempos em tempos, os arquivos de histórico que o Claude Code, o Codex e o Gemini CLI já gravam no seu disco, calcula os totais e mostra numa janela pequena. Ele não conversa com nenhum servidor.

## Sumário

- [Visão geral](#visão-geral)
- [Organização do repositório](#organização-do-repositório)
- [O ciclo de atualização](#o-ciclo-de-atualização)
- [Fontes: onde os históricos são procurados](#fontes-onde-os-históricos-são-procurados)
- [O monitor: de arquivos para linhas](#o-monitor-de-arquivos-para-linhas)
- [Leitores de cada agente](#leitores-de-cada-agente)
- [Como os números são calculados](#como-os-números-são-calculados)
- [Sessões ao vivo e pedidos de aprovação](#sessões-ao-vivo-e-pedidos-de-aprovação)
- [Integrações opcionais e a ponte](#integrações-opcionais-e-a-ponte)
- [O assistente de configuração (scan)](#o-assistente-de-configuração-scan)
- [O aplicativo Tauri](#o-aplicativo-tauri)
- [A interface](#a-interface)
- [Preferências e arquivos do próprio Pulso](#preferências-e-arquivos-do-próprio-pulso)
- [Decisões de projeto](#decisões-de-projeto)
- [Limites conhecidos](#limites-conhecidos)

## Visão geral

```mermaid
flowchart LR
  subgraph Disco["Seu disco (só leitura)"]
    C["~/.claude/projects/**/*.jsonl"]
    X["~/.codex/sessions/**/*.jsonl"]
    G["~/.gemini/tmp/*/chats/session-*.json"]
    W["\\\\wsl.localhost\\&lt;distro&gt;\\home\\..."]
  end
  subgraph Core["pulso-core (Rust, sem interface)"]
    S["sources.rs<br/>descobre as pastas"]
    M["monitor.rs<br/>indexa e agrega"]
    R["readers.rs<br/>entende cada formato"]
  end
  subgraph App["pulso (Tauri 2)"]
    L["laço de 2,5 s"]
    T["bandeja e notificações"]
    E["evento pulso:state"]
  end
  UI["src/ui<br/>HTML + CSS + JS puro"]

  C & X & G & W --> S --> M --> R --> M
  L --> M
  M --> L --> T
  L --> E --> UI
  UI -- "invoke(...)" --> App
```

O projeto tem três partes que compilam separadamente:

| Parte | Linguagem | O que faz |
| --- | --- | --- |
| `core/` (`pulso-core`) | Rust | Toda a lógica: achar as pastas, ler os históricos, contar tokens, montar a lista de atividade, instalar e remover integrações, procurar agentes instalados. Não depende do Tauri e é coberta pelos testes. |
| `src-tauri/` (`pulso`) | Rust + Tauri 2 | O aplicativo: janela, bandeja, notificações, preferências, início automático, modo barra de tarefas. Chama o `core` e entrega o resultado para a interface. |
| `src/ui/` | HTML, CSS e JavaScript sem framework | O que aparece na tela. Recebe o estado pronto e só desenha. |
| `bridge/` | Go | Um executável pequeno usado **apenas** pelas integrações opcionais. Ele é chamado pelo Claude Code ou pelo Codex e grava um arquivo JSON que o Pulso lê depois. |

## Organização do repositório

```text
pulso/
├── Cargo.toml              # workspace: core + src-tauri, perfil release enxuto
├── .cargo/config.toml      # Windows: CRT estático, para o .exe rodar sem instalar nada
├── core/
│   ├── src/
│   │   ├── lib.rs          # Provider (Claude, Codex, Gemini), platform(), now_ms()
│   │   ├── sources.rs      # pastas locais, distros do WSL, pastas escolhidas pela pessoa
│   │   ├── monitor.rs      # LocalMonitor: índice, leitura incremental, agregação
│   │   ├── readers.rs      # interpreta cada linha/arquivo de cada agente
│   │   ├── integrations.rs # liga/desliga a integração do Claude e do Codex
│   │   ├── scan.rs         # assistente: o que está instalado e onde
│   │   ├── storage.rs      # leitura de JSON e listagem de pastas
│   │   ├── process.rs      # processos sem janela, com tempo limite; PID vivo
│   │   └── js.rs           # regras de conversão no estilo JavaScript (veja "Decisões")
│   └── tests/              # testes de integração com pastas temporárias
├── src-tauri/
│   ├── src/main.rs         # comandos, laço de atualização, bandeja, barra, notificações
│   ├── src/autostart.rs    # registro Run (Windows) e .desktop (Linux)
│   ├── tauri.conf.json     # janela, CSP, empacotamento
│   ├── capabilities/       # permissões mínimas da janela
│   └── icons/
├── src/ui/
│   ├── index.html
│   ├── ui.js               # toda a interface
│   ├── pulso-api.js        # camada fina sobre window.__TAURI__
│   ├── styles.css
│   └── assets/             # fonte Inter (OFL), ícones da bandeja
├── bridge/                 # pulso-bridge em Go
├── scripts/                # builds e capturas de tela
└── docs/
```

## O ciclo de atualização

Quando o aplicativo abre (`setup` em `src-tauri/src/main.rs`), duas threads são criadas:

1. **Atualização** – faz uma leitura completa imediatamente (`refresh(&app, true)`) e depois repete a cada **2,5 segundos** (`INTERVAL`).
2. **Observador da barra** – a cada **500 ms** confere se o modo barra de tarefas precisa ser reposicionado ou escondido (por exemplo, quando um jogo entra em tela cheia no Windows).

Cada `refresh` segue estes passos:

1. Tenta pegar a trava `reading` com `try_lock`. Se outra leitura ainda estiver em andamento e esta não for forçada, ela é simplesmente pulada. Assim, um disco lento nunca empilha leituras.
2. Chama `monitor.collect(now, force)` e descobre, para cada agente, onde as integrações devem ser instaladas (`monitor.target`). As duas chamadas rodam dentro de `catch_unwind`: se algo inesperado acontecer, o app continua aberto e mostra um aviso no rodapé em vez de fechar.
3. Calcula quais notificações são novas (`pending_notices`) e quantas sessões estão aguardando você.
4. Atualiza o ícone da bandeja **só quando** esse número muda: o ícone normal ou o ícone com destaque e a dica "N aguardando".
5. Mostra as notificações do sistema e emite o evento `pulso:state` com o estado completo para a interface.

O botão de atualizar da interface chama o comando `refresh`, que força uma nova varredura das pastas.

## Fontes: onde os históricos são procurados

Uma **fonte** (`Source`) é um lugar com as três pastas de agentes: a do Claude, a do Codex e a do Gemini. `core/src/sources.rs` monta a lista de fontes:

| Fonte | Como é encontrada |
| --- | --- |
| **Este computador** (`local`) | A pasta pessoal (`home_dir`) com `.claude`, `.codex` e `.gemini`. As variáveis `CLAUDE_CONFIG_DIR`, `CODEX_HOME` e `GEMINI_CLI_HOME` são respeitadas quando existem. |
| **Distros do WSL** (só Windows) | `wsl.exe --list --running --quiet` lista as distros **que já estão ligadas**. Para cada uma, o Pulso procura as pastas pessoais em `\\wsl.localhost\<distro>\home\*` (e `\\wsl$\...` como alternativa) e em `/root`. A lista é refeita a cada **60 s** (`DISCOVERY_INTERVAL`) ou quando você pede. Defina `PULSO_WSL=0` para desligar essa busca. |
| **Pastas escolhidas** | Em Preferências → Suas IAs você pode adicionar uma pasta (um backup, outro usuário, um disco externo). `scan::custom_source` aceita uma pasta pessoal que contenha `.claude`, `.codex` ou `.gemini`, ou a própria pasta de um agente, desde que ela tenha os arquivos que só esse agente cria (veja "marcadores" abaixo). |

**O Pulso nunca liga uma distro do WSL sozinho.** Listar distros paradas (`all_distros`) não as inicia. A única função que inicia uma distro é `wake_distro`, e ela só roda quando você clica no botão correspondente do assistente. O nome recebido é validado antes de ser passado ao `wsl.exe`.

Fontes duplicadas (por exemplo, uma pasta escolhida que aponta para a mesma pasta local) são detectadas por `same_logs` e ignoradas.

## O monitor: de arquivos para linhas

`LocalMonitor` (`core/src/monitor.rs`) guarda entre uma atualização e outra:

- `readers`: um leitor incremental por arquivo de histórico e por agente.
- `index`: a lista de arquivos recentes de cada agente.
- `known`: o que já se sabe de cada fonte (sessões ao vivo, aprovações, limites).

### 1. Indexação

Uma nova varredura de pastas acontece quando a atualização é forçada, quando ainda não há índice, ou a cada **8 segundos** (`SCAN_INTERVAL`). Para cada fonte e agente, `index_sessions` lista os arquivos:

| Agente | Arquivos |
| --- | --- |
| Claude Code | `<claude>/projects/**/*.jsonl` (os subagentes, "sidechains", são marcados para não virarem linhas próprias) |
| Codex | `<codex>/sessions/AAAA/MM/DD/*.jsonl` |
| Gemini CLI | `<gemini>/tmp/<projeto>/chats/session-*.json` |

Só entram arquivos modificados nos **últimos 7 dias** (`RECENT`), ordenados do mais novo para o mais antigo e limitados a **180 por agente** (`MAX_FILES`). Se o limite cortar arquivos do dia de hoje, o total é marcado como **parcial** e a interface mostra isso.

### 2. Leitura incremental

`update_logs` mantém um leitor só para os arquivos do índice. Cada leitor lembra até onde já leu e, a cada ciclo, lê **só o que foi acrescentado**, em blocos de **512 KiB** (`CHUNK_SIZE`). Na primeira vez, arquivos grandes são lidos a partir do fim e o começo (os primeiros **96 KiB**, `HEAD_SIZE`) é lido para pegar o nome e o projeto da sessão.

Proteções:

- Se o arquivo ficou **menor** do que a posição salva, ou se o **inode mudou** (o arquivo foi recriado), o leitor recomeça do zero.
- Uma linha maior que **3 MiB** (`MAX_LINE`) é descartada em vez de travar a memória.
- Um erro de leitura descarta o leitor; ele é recriado no próximo ciclo.
- Leitores de arquivos que saíram do índice são liberados.

### 3. Agregação

Para cada fonte ativa, o monitor também lê as sessões ao vivo do Claude, os pedidos de aprovação do Codex e o `limits.json` (veja as próximas seções). Depois:

1. Sessões ao vivo e aprovações de várias fontes são unidas pelo registro mais recente (`at`). Para os limites, vence o relatório mais novo.
2. Cada sessão vira uma ou mais **linhas** de atividade (`Activity`) com tipo `working` (em andamento), `waiting` (aguardando você), `done` (concluída) ou `error`.
3. Subagentes não viram linhas e sessões repetidas são unidas.
4. Linhas em aberto (em andamento ou aguardando) aparecem primeiro, e o histórico é limitado a **70 linhas**.
5. Uma sessão sem novidade há mais de **90 minutos** (`ACTIVE_TIMEOUT`) deixa de ser considerada "em andamento".
6. A lista `sources` informa à interface de quais lugares vieram os dados, como "Windows" ou "Ubuntu".

O resultado é um `Snapshot` com `providers` (cartões), `rows` (atividade) e `sources`.

## Leitores de cada agente

`core/src/readers.rs` transforma cada registro em mudanças na sessão (`Session`):

| Evento no histórico | Efeito |
| --- | --- |
| Mensagem sua ou uso de ferramenta | Sessão **em andamento** |
| Resposta final do assistente | Linha **concluída**, com o texto da resposta |
| Erro da API ou do turno | Linha **com erro** |
| Claude: `AskUserQuestion` sem resposta | **Aguardando você** (motivo `input`) |
| Claude: `ExitPlanMode` sem resposta | **Aguardando aprovação do plano** (motivo `approval`) |
| Codex: `request_user_input` sem resposta | **Aguardando você** (motivo `input`) |
| Codex: `event_msg` → `token_count` | Soma de tokens e limites (`rate_limits.primary` = janela curta, `secondary` = semanal) |
| Gemini: arquivo `session-*.json` | Mensagens e `tokens.total` de cada resposta |

Os textos são limpos antes de chegar à tela: as marcações internas são removidas, os espaços são normalizados e o tamanho é limitado. Cada sessão guarda no máximo as **16** últimas entradas de histórico.

## Como os números são calculados

| Agente | Tokens do dia | Limites |
| --- | --- | --- |
| **Claude Code** | Soma de `input_tokens + output_tokens + cache_creation_input_tokens + cache_read_input_tokens` de cada resposta. Cada `message.id` é contado **uma vez**, porque o Claude grava a mesma resposta em várias linhas. | Os arquivos de histórico não trazem os limites. Eles só aparecem com a integração opcional "Limites do Claude Code", que lê o que o próprio Claude Code passa para a barra de status. |
| **Codex** | A diferença entre um `total_token_usage.total_tokens` e o anterior. Depois de uma leitura truncada, o próximo total vira a nova base, para não contar tudo de novo. | `rate_limits` do próprio histórico: `primary` (janela de 5 h) e `secondary` (semanal), com o percentual usado e o horário de reinício. |
| **Gemini CLI** | `tokens.total` de cada resposta. | Não informados pelo Gemini CLI. |

"Hoje" é o dia no fuso horário do seu computador (`js::local_day`). Um limite é considerado **desatualizado** quando o horário de reinício já passou ou, se não houver horário, quando o último relatório tem mais de 7 dias. A interface mostra esse estado em vez de um número velho.

## Sessões ao vivo e pedidos de aprovação

### Claude Code

O Claude Code grava um arquivo por sessão aberta em `<claude>/sessions/*.json`, com `sessionId`, `pid` e `status`. O Pulso considera a sessão viva quando:

- **No mesmo sistema**: o processo `pid` existe. No Linux, sessões de outro *namespace* de PID (outro contêiner) são ignoradas.
- **No WSL, visto do Windows**: o Windows não consegue consultar processos do Linux, então o Pulso lê `\\wsl.localhost\<distro>\proc\<pid>\stat` e confere se o horário de início bate com o `procStart` gravado. Assim, um PID reaproveitado por outro programa não é confundido com a sessão.

Uma sessão viva com `status: "waiting"` mais recente que o último progresso vira **aguardando você** (motivo `attention`).

### Codex

O Codex não grava um pedido de aprovação no histórico enquanto espera. Com a integração "Aprovações do Codex" ligada, o hook `PermissionRequest` chama a ponte, que grava `<codex>/pulso/approvals/<sha256(sessão)>.json`. O Pulso lê esses arquivos e mostra a sessão como **aguardando aprovação** (motivo `approval`). Quando a sessão volta a andar, a linha some.

## Integrações opcionais e a ponte

As integrações ficam **desligadas** até você clicar em "Ativar" em Preferências. Elas existem porque dois dados não aparecem nos históricos: os limites do Claude e os pedidos de aprovação do Codex.

### A ponte (`bridge/`)

Um executável Go sem dependências, compilado com `CGO_ENABLED=0 go build -trimpath -ldflags="-s -w"`. As cópias para Linux e Windows vão embutidas no Pulso. Ao ativar uma integração, a cópia certa é gravada em `<pasta do agente>/pulso/pulso-bridge` (ou `.exe`) com permissão `0700`. No WSL, a permissão é aplicada com `wsl.exe -d <distro> --exec chmod 700`.

| Verbo | Quem chama | O que faz |
| --- | --- | --- |
| `claude-status` | Claude Code, como comando da barra de status | Lê o JSON da entrada padrão e grava `pulso/limits.json` com `five_hour`, `seven_day` e `spend_limit`. Depois **repassa a mesma entrada para a barra de status que você já tinha**, para ela continuar aparecendo igual. |
| `codex-approval` | Codex, pelo hook `PermissionRequest` | Grava `pulso/approvals/<sha256(sessão)>.json` com o horário, o nome da pasta do projeto (**só o nome final**, não o caminho) e no máximo 700 caracteres da mensagem. |

A ponte lê no máximo **8 MB** da entrada, cria pastas com permissão `0700` e nunca acessa a rede.

### Como a configuração é alterada (`core/src/integrations.rs`)

**Claude Code:** `settings.json` → `statusLine`.

- **Ao ativar:** a barra de status atual é copiada para `pulso/statusline.json` e substituída pelo comando da ponte.
- **Barra que não é um comando:** se a sua barra de status não for do tipo comando, a integração **se recusa** a substituí-la.
- **Ao desativar:** a barra de status original é restaurada do backup e o `limits.json` é apagado.

**Codex:** `hooks.json` → `hooks.PermissionRequest`.

- **Ao ativar:** é acrescentada **uma** entrada `{type: "command", command, timeout: 3, statusMessage: "Pulso"}`.
- **Ao desativar:** só essa entrada é removida. Os seus outros hooks ficam como estavam.

Garantias para os dois casos:

- O arquivo é lido de novo imediatamente antes de gravar. Se mudou nesse meio-tempo (por exemplo, porque você o editou), a gravação é cancelada.
- A permissão original do arquivo é mantida.
- No Windows, o comando passa por `powershell.exe -NoLogo -NoProfile -NonInteractive -EncodedCommand`, para que caminhos com espaços ou acentos funcionem sem problemas de aspas.
- A integração é instalada na fonte que você mais usa: a que tem o histórico modificado mais recentemente (`monitor.target`). A interface mostra onde ela foi instalada, por exemplo "Ubuntu".

## O assistente de configuração (scan)

`core/src/scan.rs` responde "quais IAs você usa e onde", sem mudar nada:

| Estado | Significado |
| --- | --- |
| `found` | Há histórico de conversas: o Pulso já mostra os dados. |
| `installed` | O programa está instalado, mas ainda não há conversas. |
| `missing` | Não foi encontrado. |

Um agente conta como **instalado** quando qualquer um destes aparece:

- **O programa** (`claude`, `codex` ou `gemini`): no `PATH`, `~/.local/bin`, `~/.claude/local`, `~/.bun/bin`, `~/.npm-global/bin`, `%APPDATA%\npm`, `/usr/local/bin` ou `/opt/homebrew/bin`.
- **A extensão de editor:** `anthropic.claude-code-*` ou `openai.chatgpt-*` em `.vscode`, `.vscode-insiders`, `.cursor`, `.windsurf` ou `.vscode-server`.
- **O aplicativo de desktop do Claude:** `%LOCALAPPDATA%\AnthropicClaude`, `%APPDATA%\Claude` ou `~/.config/Claude`.
- **Arquivos que só o agente cria:**

| Agente | Marcadores |
| --- | --- |
| Claude Code | `history.jsonl`, `settings.json`, `.credentials.json`, `statsig` |
| Codex | `config.toml`, `auth.json`, `history.jsonl`, `version.json` |
| Gemini CLI | `settings.json`, `oauth_creds.json`, `google_accounts.json`, `installation_id` |

O Pulso só verifica se esses arquivos **existem**. O conteúdo deles (incluindo credenciais) nunca é lido.

O scan também informa quais distros do WSL estão desligadas, para o assistente oferecer "Ligar e procurar".

## O aplicativo Tauri

### Comandos expostos para a interface

| Comando | O que faz |
| --- | --- |
| `state` | Devolve o último estado calculado. |
| `refresh` | Força uma nova leitura completa. |
| `preference` | Altera uma preferência. Só as chaves e os tipos conhecidos são aceitos (`valid_preference`). |
| `integrate` | Liga ou desliga uma integração. |
| `scan` | Roda o assistente. |
| `wake_distro` | Liga uma distro do WSL (só por clique). |
| `pick_folder` / `remove_folder` | Adiciona ou remove uma pasta escolhida. |
| `minimize`, `move_bar`, `quit` | Controle da janela e da barra. |

### Segurança da janela

- **CSP restrita:** `default-src 'none'`. Scripts, estilos, imagens e fontes só podem vir do próprio app, e conexões só são permitidas para a ponte IPC do Tauri. Não há nenhum recurso remoto, nem mesmo fontes.
- **Capabilities mínimas:** `core:default` e `core:window:allow-start-dragging`. A interface não tem acesso ao sistema de arquivos, a processos nem ao shell, e só consegue chamar os comandos da tabela acima.
- **Plugins:** `single-instance` (abrir de novo só foca a janela existente), `notification` e `dialog` (para escolher pastas).

### Bandeja, notificações e modos de janela

- **Bandeja:** "Abrir Pulso", "Sempre no topo", "Modo barra de tarefas" e "Sair do Pulso". Um clique com o botão esquerdo abre a janela.
- **Notificações:** são mostradas para linhas `waiting`, `done` ou `error` dos últimos **45 segundos**, no máximo **3 por ciclo**. Elas usam os títulos "Sessão aguardando", "Resposta concluída" e "A sessão encontrou um erro". No Windows, o app se registra em `HKCU\Software\Classes\AppUserModelId\io.pulsodesktop.app` para que as notificações mostrem o nome e o ícone do Pulso.
- **Modo discreto:** a janela vira um carrossel só com os cartões de consumo que você marcou.
- **Modo barra de tarefas:** uma faixa da altura da barra do sistema, que pode ser arrastada horizontalmente (`move_bar`). A posição fica salva em `barX`. No Windows, a faixa se esconde quando outro programa está em tela cheia (`desktop::fullscreen`).
- **Modo privado:** a opção "Ocultar projetos" apaga a mensagem, o nome e o projeto das linhas **antes** de enviá-las à interface (`state_value`). Assim, esses textos nem chegam à janela.

### Início automático (`autostart.rs`)

- **Windows:** valor `Pulso` em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` com `"<caminho do exe>" --autostart`. Não exige administrador.
- **Linux:** `$XDG_CONFIG_HOME/autostart/pulso.desktop` (ou `~/.config/autostart/`). Quando o Pulso roda como AppImage, o caminho gravado é o do AppImage (`$APPIMAGE`), não o da pasta temporária de montagem. O caminho é escapado conforme a especificação de *desktop entries*.
- **Ao iniciar com `--autostart`:** o Pulso abre direto na bandeja, sem mostrar a janela, quando a bandeja está disponível e o modo barra está desligado.

## A interface

`src/ui` é HTML, CSS e JavaScript puro, sem framework, sem bundler e sem dependências de npm. `pulso-api.js` é uma camada fina sobre `window.__TAURI__` (`invoke` e `listen`). `ui.js` recebe o estado e redesenha:

- **Consumo:** um cartão por agente com tokens de hoje, as barras dos limites e "reinicia em…". Logo abaixo fica a atividade recente.
- **Atividade:** a lista completa, com os filtros Todas, Aguardando, Em andamento e Concluídas.
- **Preferências** e o **assistente** são `<dialog>` nativos.

A fonte Inter vai junto com o app (`assets/inter.woff2`, licença OFL em `assets/Inter-OFL.txt`), porque a CSP não permite baixar fontes.

As capturas de tela de `docs/screenshots` são geradas por `scripts/screenshots.cjs`: a interface roda num Chromium headless com um `__TAURI__` falso e dados inventados. Nenhum dado real aparece nelas.

## Preferências e arquivos do próprio Pulso

| Arquivo | Conteúdo |
| --- | --- |
| `<config do app>/settings.json` | Preferências, gravadas com permissão `0600`. No Windows fica em `%APPDATA%\io.pulsodesktop.app\` e no Linux em `~/.config/io.pulsodesktop.app/`. |
| `<dados locais do app>/bridges/` | As cópias da ponte extraídas do executável, usadas ao ativar uma integração. |

Chaves de `settings.json`:

| Chave | Padrão | Significado |
| --- | --- | --- |
| `pinned` | `true` | Sempre no topo |
| `notifications` | `true` | Notificações do sistema |
| `private` | `false` | Ocultar projetos |
| `discreet` | `false` | Modo discreto |
| `taskbar` | `false` | Modo barra de tarefas |
| `autostart` | `false` | Iniciar com o sistema |
| `barX` | – | Posição horizontal da barra |
| `discreetCards` | todos | Cartões que aparecem no carrossel |
| `setupDone` | `false` | Se o assistente já foi concluído |
| `folders` | `[]` | Pastas escolhidas por você |

A lista completa do que é lido e gravado, e como apagar tudo, está em [PRIVACY.md](PRIVACY.md).

## Decisões de projeto

- **Só leitura dos históricos.** O Pulso nunca altera um arquivo de conversa. As únicas escritas fora da pasta do próprio app são as das integrações, que você liga explicitamente e que são desfeitas ao desligar.
- **Nenhuma rede.** Não há telemetria, verificação de atualização nem chamada a APIs. Os limites vêm do que os próprios agentes já gravam ou repassam localmente.
- **Leitura incremental.** Os históricos podem ter centenas de MB. Ler só o que foi acrescentado mantém o uso de CPU e disco próximo de zero mesmo com o ciclo de 2,5 s.
- **`core` separado do app.** Toda a lógica é testável sem janela, sem Tauri e sem WebView.
- **`js.rs`.** A primeira versão do Pulso foi escrita em JavaScript. As regras de conversão de valores (o que conta como "verdadeiro", como datas são lidas, comprimento em UTF-16) foram portadas exatamente, para que os números não mudassem na migração para Rust. Os testes de `js.rs` documentam essas regras.
- **Executável único no Windows.** O CRT estático e o perfil de release (`lto`, `opt-level = "s"`, `strip`, `codegen-units = 1`) produzem um `Pulso.exe` que roda sem instalação. O WebView2 já faz parte do Windows 10 e do 11.
- **Processos sem janela e com tempo limite.** Toda chamada a `wsl.exe`, `reg.exe` ou `powershell.exe` passa por `process::run_hidden`, que esconde a janela de console, esvazia as saídas em threads separadas e encerra o processo depois do tempo limite.

## Limites conhecidos

- **macOS:** o código compila, mas não é testado nem distribuído.
- **Limites do Gemini:** o Gemini CLI não informa limites de uso, então o cartão dele mostra só os tokens.
- **Limites do Claude:** dependem da integração opcional. Sem ela, o cartão mostra só os tokens.
- **Formato dos históricos:** os formatos são internos de cada agente e podem mudar sem aviso. Quando um formato muda, abra uma issue com um trecho **anonimizado** do arquivo.
