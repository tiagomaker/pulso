# Privacidade e arquivos

Este documento lista **tudo** o que o Pulso lê e grava no seu computador. Também explica como desfazer cada alteração. Se você encontrar algo que o Pulso faz e que não está aqui, isso é um defeito: abra uma [issue](https://github.com/tiagomaker/pulso/issues).

## Sumário

- [Em resumo](#em-resumo)
- [O que o Pulso lê](#o-que-o-pulso-lê)
- [O que o Pulso nunca lê](#o-que-o-pulso-nunca-lê)
- [O que o Pulso grava](#o-que-o-pulso-grava)
- [Programas que o Pulso executa](#programas-que-o-pulso-executa)
- [O que aparece na tela e nas notificações](#o-que-aparece-na-tela-e-nas-notificações)
- [Como remover tudo](#como-remover-tudo)

## Em resumo

- **Sem internet.** O Pulso não faz nenhuma conexão de rede: não tem telemetria, análise de uso, atualização automática nem relatório de erros. A janela roda com uma política de segurança (CSP) que bloqueia qualquer endereço externo.
- **Só leitura dos históricos.** As conversas dos agentes são lidas, nunca alteradas.
- **Nada fora da pasta do app sem o seu clique.** Fora da pasta do próprio Pulso, só há gravações em três casos: quando você liga uma integração, quando liga "Iniciar com o sistema" e, no Windows, no registro das notificações.
- **Tudo reversível.** Cada alteração tem um "desligar" na interface e um passo manual descrito abaixo.

## O que o Pulso lê

As pastas abaixo são procuradas em três lugares: na sua pasta pessoal, nas distros do WSL que já estiverem ligadas e nas pastas que você adicionar em Preferências → Suas IAs. As variáveis `CLAUDE_CONFIG_DIR`, `CODEX_HOME` e `GEMINI_CLI_HOME` mudam onde fica cada pasta.

| Caminho | Para quê | Com que frequência |
| --- | --- | --- |
| `~/.claude/projects/**/*.jsonl` | Tokens, estado e trecho das sessões do Claude Code | A lista de arquivos a cada 8 s; só o conteúdo novo a cada 2,5 s |
| `~/.claude/sessions/*.json` | Saber quais sessões do Claude estão abertas (`sessionId`, `pid`, `status`) | A cada 2,5 s |
| `~/.codex/sessions/**/*.jsonl` | Tokens, limites e estado das sessões do Codex | Como no Claude |
| `~/.gemini/tmp/*/chats/session-*.json` | Tokens e estado das sessões do Gemini CLI | Como no Claude |
| `~/.claude/pulso/limits.json` | Limites do Claude (só com a integração ligada) | A cada 2,5 s |
| `~/.codex/pulso/approvals/*.json` | Pedidos de aprovação do Codex (só com a integração ligada) | A cada 2,5 s |
| `/proc/<pid>/stat` (local ou `\\wsl.localhost\<distro>\proc\...`) | Confirmar que o processo de uma sessão ainda existe | A cada 2,5 s, só para sessões abertas |
| `~/.claude/settings.json`, `~/.codex/hooks.json` | Saber se uma integração está ligada | Ao abrir Preferências e ao ligar/desligar |

Só entram na conta arquivos modificados nos **últimos 7 dias**, no máximo 180 por agente.

Ao rodar o **assistente** ("Procurar de novo"), o Pulso também verifica **se existem** (sem abrir) os seguintes itens:

- os programas `claude`, `codex` e `gemini` no `PATH` e nas pastas de instalação comuns;
- as extensões `anthropic.claude-code-*` e `openai.chatgpt-*` nas pastas do VS Code, Cursor e Windsurf;
- o aplicativo de desktop do Claude;
- arquivos que só cada agente cria, como `history.jsonl`, `config.toml` e `settings.json`.

A lista completa está em [ARCHITECTURE.md](ARCHITECTURE.md#o-assistente-de-configuração-scan).

## O que o Pulso nunca lê

- **Credenciais.** `.credentials.json`, `auth.json` e `oauth_creds.json` só têm a **existência** verificada pelo assistente. O conteúdo nunca é aberto.
- **Históricos antigos.** Arquivos com mais de 7 dias são ignorados.
- **Distros do WSL desligadas.** O Pulso nunca liga uma distro sozinho. O botão "Ligar e procurar" do assistente só aparece quando há uma distro desligada, e só roda quando você clica.
- **Qualquer coisa na internet.**

## O que o Pulso grava

### Sempre

| Onde | O quê |
| --- | --- |
| **Windows:** `%APPDATA%\io.pulsodesktop.app\settings.json`<br>**Linux:** `~/.config/io.pulsodesktop.app/settings.json` | Suas preferências (permissão `0600`). As chaves estão em [ARCHITECTURE.md](ARCHITECTURE.md#preferências-e-arquivos-do-próprio-pulso). As pastas que você adicionou ficam aqui. |
| **Windows:** `%LOCALAPPDATA%\io.pulsodesktop.app\bridges\`<br>**Linux:** `~/.local/share/io.pulsodesktop.app/bridges/` | As cópias da ponte, extraídas do executável para serem instaladas pelas integrações. |
| **Windows:** `%LOCALAPPDATA%\io.pulsodesktop.app\EBWebView\` | Cache do WebView2, criado pelo próprio Windows para desenhar a janela. |
| **Windows:** `HKCU\Software\Classes\AppUserModelId\io.pulsodesktop.app` | Nome e ícone usados pelo Windows nas notificações. Não precisa de administrador. |

### Só se você ligar "Iniciar com o sistema"

| Sistema | Onde |
| --- | --- |
| Windows | Valor `Pulso` em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, com `"<caminho do Pulso.exe>" --autostart` |
| Linux | `~/.config/autostart/pulso.desktop` (ou `$XDG_CONFIG_HOME/autostart/`) |

Desligar a opção apaga o valor ou o arquivo.

### Só se você ativar "Limites do Claude Code"

A integração é instalada na pasta do Claude que você mais usa, por exemplo a do Windows ou a do Ubuntu. A interface mostra qual foi.

| Onde | O quê |
| --- | --- |
| `~/.claude/pulso/pulso-bridge` (ou `.exe`) | A ponte, com permissão `0700` |
| `~/.claude/pulso/statusline.json` | Cópia da barra de status que você tinha antes |
| `~/.claude/settings.json` → `statusLine` | Passa a apontar para a ponte |
| `~/.claude/pulso/limits.json` | Gravado pela ponte a cada atualização da barra de status: só os percentuais e horários de reinício de `five_hour`, `seven_day` e `spend_limit` |

A ponte recebe do Claude Code o mesmo JSON que qualquer barra de status recebe. Ela **guarda só os limites** e repassa a entrada, sem mudanças, para a barra de status que você já tinha.

Ao **desativar**, a barra de status original é restaurada e o `limits.json` é apagado.

### Só se você ativar "Aprovações do Codex"

| Onde | O quê |
| --- | --- |
| `~/.codex/pulso/pulso-bridge` (ou `.exe`) | A ponte, com permissão `0700` |
| `~/.codex/hooks.json` → `hooks.PermissionRequest` | Uma entrada com `statusMessage: "Pulso"` |
| `~/.codex/pulso/approvals/<hash>.json` | Um arquivo por sessão aguardando aprovação |

Cada arquivo de aprovação guarda:

- o id da sessão e o id do turno;
- o horário;
- **só o nome final** da pasta do projeto (por exemplo, `loja-online`, e não `/home/ana/trabalho/loja-online`);
- até 700 caracteres da descrição do pedido.

O nome do arquivo é o SHA-256 do id da sessão.

Ao **desativar**, só a entrada do Pulso é removida do `hooks.json`. Seus outros hooks continuam lá.

### Cuidados ao alterar arquivos de configuração

- O arquivo é lido de novo **logo antes** de ser gravado. Se ele mudou nesse intervalo, a gravação é cancelada e você vê uma mensagem.
- A permissão original do arquivo é mantida.
- Se a sua barra de status do Claude não for um comando, a integração se recusa a substituí-la.

## Programas que o Pulso executa

Todos rodam sem abrir janela e com tempo limite. Nenhum deles acessa a rede.

| Programa | Quando | Para quê |
| --- | --- | --- |
| `wsl.exe --list --running --quiet` | Windows, a cada 60 s | Saber quais distros estão ligadas, sem ligar nenhuma |
| `wsl.exe --list --quiet` | Windows, ao rodar o assistente | Saber quais distros existem |
| `wsl.exe -d <distro> --exec true` | **Só quando você clica** em "Ligar e procurar" | Ligar a distro escolhida |
| `wsl.exe -d <distro> --exec chmod 700 <ponte>` | Ao ativar uma integração dentro do WSL | Tornar a ponte executável |
| `reg.exe` | Windows, ao ligar ou desligar "Iniciar com o sistema" e ao registrar as notificações | Gravar as chaves listadas acima |
| `pulso-bridge` | Chamada pelo **Claude Code** ou pelo **Codex**, não pelo Pulso | Gravar os limites ou o pedido de aprovação |

## O que aparece na tela e nas notificações

- **Janela:** o nome do projeto (a pasta) e um trecho da última mensagem de cada sessão. Com **Ocultar projetos** ligado, esses textos são apagados antes de chegarem à janela.
- **Notificações do sistema:** só o estado ("Sessão aguardando", "Resposta concluída" ou "A sessão encontrou um erro") e o nome do agente. **Nunca** o conteúdo da conversa nem o nome do projeto.
- **Dica da bandeja:** só a quantidade de sessões aguardando.

## Como remover tudo

### 1. Pela interface (recomendado)

1. Abra **Preferências**.
2. Em **Integrações**, clique em **Desativar** em cada integração que estiver ligada. Isso restaura a barra de status do Claude, remove o hook do Codex e apaga o `limits.json`.
3. Desligue **Iniciar com o sistema**.
4. Clique em **Sair do Pulso**.
5. Apague o `Pulso.exe` ou o AppImage. Se instalou o `.deb`, rode `sudo apt remove pulso`.

### 2. Arquivos que sobram

Depois do passo 1, ainda ficam as pastas da ponte e as preferências. Para apagá-las:

**Windows (PowerShell):**

```powershell
Remove-Item -Recurse -Force "$env:APPDATA\io.pulsodesktop.app", "$env:LOCALAPPDATA\io.pulsodesktop.app" -ErrorAction SilentlyContinue
Remove-Item -Recurse -Force "$HOME\.claude\pulso", "$HOME\.codex\pulso" -ErrorAction SilentlyContinue
reg delete "HKCU\Software\Classes\AppUserModelId\io.pulsodesktop.app" /f
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v Pulso /f
```

**Linux (e cada distro do WSL onde você ativou uma integração):**

```bash
rm -rf ~/.config/io.pulsodesktop.app ~/.local/share/io.pulsodesktop.app
rm -rf ~/.claude/pulso ~/.codex/pulso
rm -f ~/.config/autostart/pulso.desktop
```

> [!WARNING]
> **Apague as pastas `pulso` só depois de desativar as integrações.** Se você apagar `~/.claude/pulso` com a integração ainda ligada, o Claude Code vai tentar rodar uma ponte que não existe e a barra de status fica vazia. Para corrigir à mão:
>
> - **Claude Code:** em `~/.claude/settings.json`, remova a chave `statusLine` ou coloque de volta a sua barra de status antiga.
> - **Codex:** em `~/.codex/hooks.json`, remova de `hooks.PermissionRequest` a entrada com `"statusMessage": "Pulso"`.

Se você usou `CLAUDE_CONFIG_DIR` ou `CODEX_HOME`, troque `~/.claude` e `~/.codex` pelos caminhos dessas variáveis.
