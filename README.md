<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" height="96" alt="Ícone do Pulso">

# Pulso

**Monitor desktop de tokens, cotas e sessões do Claude Code, do Codex e do Gemini CLI.**

Mostra quanto você já usou hoje, quanto falta da sua cota e quais sessões estão esperando por você. Tudo é lido no seu computador e nada sai da sua máquina.

[![CI](https://github.com/tiagomaker/pulso/actions/workflows/ci.yml/badge.svg)](https://github.com/tiagomaker/pulso/actions/workflows/ci.yml)
[![Licença MIT](https://img.shields.io/badge/licen%C3%A7a-MIT-blue.svg)](LICENSE)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6)
![Linux x64](https://img.shields.io/badge/Linux-x64-FCC624)
![Tauri 2](https://img.shields.io/badge/Tauri-2-24C8DB)

[Baixar](#baixar-e-abrir) · [Como funciona](#como-o-pulso-encontra-os-dados) · [Privacidade](docs/PRIVACY.md) · [Arquitetura](docs/ARCHITECTURE.md) · [Compilar](docs/BUILD.md) · [Contribuir](CONTRIBUTING.md)

</div>

---

<p align="center">
  <img src="docs/screenshots/visao-geral.png" width="300" alt="Painel principal com o consumo do Claude Code, do Codex e do Gemini e a atividade recente">
  &nbsp;
  <img src="docs/screenshots/atividade.png" width="300" alt="Linha do tempo com sessões aguardando, concluídas e com erro">
</p>

<p align="center"><sub>As capturas usam dados fictícios, gerados por <code>scripts/screenshots.cjs</code>.</sub></p>

## Sumário

- [O que o Pulso faz](#o-que-o-pulso-faz)
- [Baixar e abrir](#baixar-e-abrir)
- [Primeira abertura: o assistente](#primeira-abertura-o-assistente)
- [Usando o Pulso](#usando-o-pulso)
- [Como o Pulso encontra os dados](#como-o-pulso-encontra-os-dados)
- [Integrações opcionais](#integrações-opcionais)
- [Como os números são calculados](#como-os-números-são-calculados)
- [Privacidade](#privacidade)
- [Perguntas frequentes](#perguntas-frequentes)
- [Desenvolvimento](#desenvolvimento)
- [Documentação](#documentação)
- [Licença](#licença)

## O que o Pulso faz

| Recurso | Descrição |
| --- | --- |
| **Consumo do dia** | Total de tokens que cada agente registrou desde a meia-noite local. |
| **Cotas** | Uso das janelas de 5 horas e de 7 dias do Claude Code e do Codex, com o horário de renovação. |
| **Atividade** | Sessões trabalhando, aguardando aprovação ou resposta, concluídas ou com erro, com um trecho da última mensagem. |
| **Avisos** | Notificação do sistema quando uma sessão pede aprovação, termina ou encontra um erro. |
| **WSL** | No Windows, soma as sessões das distros WSL em execução com as do próprio Windows. |
| **Modo discreto** | Janela de 300 px com um carrossel só com os cartões de consumo. |
| **Modo barra de tarefas** | Faixa fina sobre a barra de tarefas, que não rouba o foco e some em jogos de tela cheia. |
| **Assistente** | Na primeira abertura, procura as IAs instaladas e explica o que encontrou, em linguagem simples. |
| **Portátil** | Um arquivo só, sem instalador: baixe e abra. |

O Pulso só **lê** os registros que os próprios agentes já gravam no disco. Ele não usa chaves de API, não faz login em nenhum serviço e não envia dados pela rede.

## Baixar e abrir

Baixe o arquivo da sua plataforma na [página de versões](https://github.com/tiagomaker/pulso/releases/latest).

| Sistema | Arquivo | Como abrir |
| --- | --- | --- |
| Windows 10/11 x64 | `Pulso.exe` (cerca de 14 MB) | Dê dois cliques. Usa o WebView2, que já vem no Windows. |
| Linux x64, qualquer distro | `Pulso_<versão>_amd64.AppImage` | `chmod +x Pulso_*.AppImage` e abra o arquivo. O WebKitGTK vai dentro dele. |
| Debian e Ubuntu | `Pulso_<versão>_amd64.deb` | `sudo apt install ./Pulso_<versão>_amd64.deb`. Coloca o Pulso no menu de aplicativos e usa o `libwebkit2gtk-4.1-0` do sistema. |

> [!NOTE]
> **Aviso do SmartScreen no Windows.** O `Pulso.exe` ainda não tem assinatura Authenticode, então o Windows pode mostrar "O Windows protegeu o computador". Clique em **Mais informações → Executar assim mesmo**. Para conferir que o arquivo é o publicado aqui, compare o SHA-256 com o da página de versões:
>
> ```powershell
> Get-FileHash .\Pulso.exe -Algorithm SHA256
> ```
>
> Os executáveis são compilados pelo GitHub Actions e têm atestação de procedência. Veja [como conferir um executável](SECURITY.md#como-conferir-um-executável).

> [!TIP]
> **Bandeja no GNOME.** No Linux, a bandeja e a posição da janela dependem do ambiente gráfico. No GNOME, o ícone da bandeja só aparece com a extensão [AppIndicator](https://extensions.gnome.org/extension/615/appindicator-support/).

Para remover o Pulso, desative as integrações em **Preferências** (se tiver ligado alguma), desligue **Iniciar com o sistema** e apague o arquivo. O passo a passo completo, com todos os arquivos que o Pulso cria, está em [docs/PRIVACY.md](docs/PRIVACY.md#como-remover-tudo).

## Primeira abertura: o assistente

<img src="docs/screenshots/assistente.png" width="300" align="right" alt="Assistente de configuração mostrando as IAs encontradas">

Na primeira vez que o Pulso abre, um assistente procura as IAs de programação no computador e mostra o resultado de cada uma:

- **Encontrada**: já existem conversas gravadas e o Pulso consegue mostrá-las. O assistente diz onde as encontrou (por exemplo, "Windows" e "Ubuntu").
- **Instalada**: o programa, a extensão do editor ou o app do Claude está no computador, mas ainda não há conversas. Basta usar a IA uma vez.
- **Não encontrada**: nada dela neste computador.

O assistente também:

- lista as **distros WSL desligadas** e oferece um botão para ligar cada uma. O Pulso nunca liga uma distro sozinho;
- permite **adicionar outras pastas**, como a de outro usuário, uma cópia ou um disco externo. Você pode escolher a pasta `.claude`, `.codex` ou `.gemini`, ou a pasta do usuário que contém uma delas;
- oferece ligar a **leitura da cota do Claude** (veja [Integrações opcionais](#integrações-opcionais)).

Para rodar o assistente de novo, abra **Preferências → Suas IAs → Procurar de novo**.

<br clear="right">

## Usando o Pulso

### Botões do topo

Da esquerda para a direita:

| Botão | Ação |
| --- | --- |
| Preferências | Abre o painel de preferências. |
| Fixar | Mantém a janela por cima das outras. |
| Olho | Liga o modo discreto. |
| Barra | Liga o modo barra de tarefas. |
| `–` | Minimiza o Pulso. O monitoramento continua. |
| `×` | Encerra o Pulso. |

O menu do ícone da bandeja tem **Abrir Pulso**, **Sempre no topo**, **Modo barra de tarefas** e **Sair do Pulso**. Um clique no ícone abre a janela. O ícone muda quando alguma sessão está aguardando você.

### Modo discreto

<img src="docs/screenshots/modo-discreto.png" width="220" align="right" alt="Modo discreto com o cartão do Claude Code">

A janela encolhe para 300 px e mostra só os cartões de consumo, em carrossel:

- o cartão muda a cada 6 segundos e para enquanto o mouse estiver sobre ele;
- os pontos embaixo do cartão trocam de agente;
- em **Preferências → Carrossel do modo discreto**, você escolhe quais agentes aparecem. Pelo menos um fica marcado.

<br clear="right">

### Modo barra de tarefas

<p><img src="docs/screenshots/modo-barra.png" width="470" alt="Faixa do modo barra de tarefas com três agentes"></p>

O Pulso vira uma faixa da altura da barra de tarefas, por cima dela:

- mostra lado a lado os mesmos agentes do carrossel, com as janelas de 5 h e de 7 dias ou os tokens do dia;
- arraste a faixa para os lados para mudar a posição, que fica salva;
- a faixa **não recebe o foco** e não aparece na barra de tarefas, então não atrapalha o que você está usando;
- no Windows, ela **some enquanto um jogo, vídeo ou apresentação ocupa a tela inteira** do monitor dela e volta quando o app sai da tela cheia;
- o botão de expandir ou um duplo clique voltam para a janela normal. A bandeja também liga e desliga o modo;
- se o Pulso abrir junto com o sistema, a faixa continua visível.

### Preferências

<img src="docs/screenshots/preferencias.png" width="260" align="right" alt="Painel de preferências">

| Opção | Padrão | O que faz |
| --- | --- | --- |
| Sempre no topo | Ligado | Mantém a janela por cima das outras (o mesmo que o botão de fixar). |
| Notificações do sistema | Ligado | Avisos de sessões aguardando, respostas concluídas e erros. |
| Ocultar projetos | Desligado | Esconde os nomes dos projetos e o texto das sessões. |
| Iniciar com o sistema | Desligado | Abre o Pulso na bandeja ao entrar no computador. |
| Carrossel do modo discreto | Todos | Quais agentes aparecem no modo discreto e na faixa. |
| Suas IAs | — | Abre o assistente de novo com **Procurar de novo**. |
| Integrações | Desligadas | Liga e desliga os limites do Claude Code e as aprovações do Codex. |

O rodapé das preferências tem **Ver demonstração**, que preenche o painel com dados de exemplo sem tocar nos seus, e **Sair do Pulso**.

**Iniciar com o sistema**:

- **Windows**: grava o valor `Pulso` em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`;
- **Linux**: cria `~/.config/autostart/pulso.desktop` (ou dentro de `$XDG_CONFIG_HOME`), apontando para o AppImage quando o Pulso roda a partir dele.

Se você mover o `Pulso.exe` ou o AppImage de lugar, desligue e ligue a opção de novo para atualizar o caminho.

<br clear="right">

## Como o Pulso encontra os dados

Os agentes já gravam cada conversa em arquivos locais. O Pulso lê esses arquivos a cada poucos segundos, só a parte nova, e monta o painel.

| Agente | Pasta padrão | Variável que muda a pasta | Arquivos lidos |
| --- | --- | --- | --- |
| Claude Code | `~/.claude` | `CLAUDE_CONFIG_DIR` | `projects/**/*.jsonl` |
| Codex | `~/.codex` | `CODEX_HOME` | `sessions/**/*.jsonl` |
| Gemini CLI | `~/.gemini` | `GEMINI_CLI_HOME` | `tmp/<projeto>/chats/session-*.json` |

No Windows, `~` é a pasta do seu perfil (`C:\Users\<você>`). Conversas feitas pela extensão do VS Code, do Cursor ou do Windsurf e pela aba Code do app do Claude entram na contagem, porque essas ferramentas gravam nas mesmas pastas.

### WSL no Windows

Se você usa as IAs dentro do WSL, o Pulso também as encontra:

- ele lê as distros **em execução** por `\\wsl.localhost\<distro>` e procura `.claude`, `.codex` e `.gemini` em cada pasta de `/home` e em `/root`;
- os tokens das distros são somados aos do Windows, e o rodapé mostra quais distros entraram na leitura;
- **distros paradas não são ligadas**. Os números delas ficam como estavam até a distro voltar a rodar, ou até você ligá-la pelo assistente;
- a lista de distros é atualizada a cada minuto;
- para desligar a leitura do WSL, abra o Pulso com a variável `PULSO_WSL=0`.

Os detalhes do que é lido, com que frequência e com quais limites estão em [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Integrações opcionais

Sem nenhuma integração, o Pulso já mostra tokens e atividade dos três agentes. Duas informações, porém, só existem enquanto o agente roda e não vão para os arquivos de conversa. Para elas, o Pulso oferece integrações que você liga e desliga em **Preferências → Integrações**.

### Cota do Claude Code

O Claude Code informa a cota de 5 horas e de 7 dias apenas para a [linha de status](https://code.claude.com/docs/en/statusline). Ao ligar a integração:

1. o Pulso copia um pequeno programa, o **conector** (`pulso-bridge`), para `~/.claude/pulso/`;
2. define o conector como `statusLine` em `~/.claude/settings.json`;
3. se você já tinha uma linha de status, ela é guardada em `~/.claude/pulso/statusline.json` e continua aparecendo: o conector repassa a entrada para ela e devolve a saída dela;
4. a cada resposta, o conector grava a cota em `~/.claude/pulso/limits.json`, que o Pulso lê.

As cotas aparecem depois da próxima resposta no terminal, nos planos que informam esses dados. Ao desligar, o Pulso restaura a linha de status anterior e apaga `limits.json`. Se a linha de status atual não for do tipo comando, o Pulso não mexe nela.

### Avisos de aprovação do Codex

O Codex grava as cotas nos próprios registros, então elas aparecem sem integração. Para saber **quando uma sessão pede aprovação**, o Pulso usa os [hooks do Codex](https://developers.openai.com/codex/hooks). Ao ligar:

1. o conector é copiado para `~/.codex/pulso/`;
2. um hook chamado **Pulso** é adicionado a `hooks.PermissionRequest` em `~/.codex/hooks.json`;
3. quando o Codex pede aprovação, o conector grava um resumo em `~/.codex/pulso/approvals/` e o Pulso mostra o aviso.

Revise o hook em `/hooks` no terminal ou em **Configurações → Hooks** no Codex. Ao desligar, o Pulso remove apenas o hook dele.

### Garantias das integrações

- **Nada é alterado sem você pedir.** As integrações começam desligadas.
- **Edição cuidadosa.** Antes de gravar, o Pulso lê o arquivo de novo e desiste se ele mudou nesse meio-tempo. As permissões originais do arquivo são mantidas.
- **Reversível.** Tudo fica na subpasta `pulso` de cada agente, e desligar a integração desfaz a alteração.
- **No lugar certo.** A integração é instalada onde o agente foi usado por último. Se for uma distro WSL, o conector instalado é a versão Linux, dentro da própria distro.

> [!NOTE]
> O Gemini CLI não grava cotas localmente, por isso o cartão dele mostra "Sem limites informados".

## Como os números são calculados

- **Tokens do dia**: somam os registros que o Pulso consegue ler desde a meia-noite local, em todos os lugares encontrados (Windows, distros WSL e pastas extras).
- **Claude Code**: `input_tokens + output_tokens + cache_creation_input_tokens + cache_read_input_tokens` de cada resposta. A mesma mensagem nunca é contada duas vezes. Os tokens de cache entram na conta, por isso o total costuma ser bem maior que o texto trocado.
- **Codex**: a diferença do `total_token_usage.total_tokens` entre um evento e o anterior.
- **Gemini CLI**: o campo `tokens.total` de cada resposta.
- **Histórico parcial**: se algum arquivo do dia não puder ser lido inteiro, o cartão avisa que o total é parcial.
- **Cotas**: mostram o último valor informado e o horário de renovação. Quando a janela expira sem dado novo, o cartão fica aguardando a próxima informação.
- **Sessões**: aparecem as dos últimos 7 dias. Uma sessão sem novidade por 90 minutos deixa de contar como ativa.

## Privacidade

Resumo:

- o Pulso **não acessa a internet**. Não há telemetria, análise de uso, atualização automática ou envio de relatórios de erro;
- ele lê as conversas apenas para contar tokens e mostrar o estado e um trecho de cada sessão. A opção **Ocultar projetos** esconde nomes e trechos;
- as notificações do sistema mostram apenas o estado e o nome do agente, nunca o conteúdo;
- a interface roda com uma política de segurança de conteúdo (CSP) que bloqueia qualquer conexão externa.

A lista completa do que é lido e gravado, com caminhos, chaves de registro e como remover tudo, está em **[docs/PRIVACY.md](docs/PRIVACY.md)**.

## Perguntas frequentes

<details>
<summary><strong>Preciso de chave de API ou de login?</strong></summary>

Não. O Pulso só lê os arquivos que o Claude Code, o Codex e o Gemini CLI já gravam no seu computador.
</details>

<details>
<summary><strong>Por que o total do Claude é tão maior que o que eu vejo no terminal?</strong></summary>

Porque o Pulso soma também os tokens de cache (`cache_creation` e `cache_read`), que costumam ser a maior parte do consumo em conversas longas.
</details>

<details>
<summary><strong>A cota do Claude não aparece.</strong></summary>

Em **Preferências → Integrações → Limites do Claude Code**, clique em **Ativar** e mande uma mensagem no Claude Code. A cota chega na próxima resposta, se o seu plano informar esses dados. Ela também não aparece se a sua linha de status não for do tipo comando, porque o Pulso não a substitui.
</details>

<details>
<summary><strong>Uso as IAs no WSL e nada aparece.</strong></summary>

A distro precisa estar rodando. Abra o assistente (**Preferências → Suas IAs → Procurar de novo**) e use o botão para ligar a distro, ou abra um terminal dela. Confira também se o Pulso não foi aberto com `PULSO_WSL=0`.
</details>

<details>
<summary><strong>Uso as IAs em outra pasta, outro usuário ou outro computador.</strong></summary>

No assistente, use **Outras pastas** e escolha a pasta `.claude`, `.codex` ou `.gemini`, ou a pasta do usuário que contém uma delas. Pode ser uma cópia ou um disco externo.
</details>

<details>
<summary><strong>O Pulso deixa o computador lento?</strong></summary>

Não deve. Ele lê só o trecho novo de cada arquivo, no máximo 180 arquivos recentes, em blocos de 512 KiB, numa thread separada da interface. A janela atualiza a cada 2,5 segundos e a busca por arquivos novos roda a cada 8 segundos.
</details>

<details>
<summary><strong>Tem versão para macOS?</strong></summary>

Ainda não há pacote para macOS. O código evita depender de uma plataforma específica, e contribuições para isso são bem-vindas. Veja [CONTRIBUTING.md](CONTRIBUTING.md).
</details>

## Desenvolvimento

O Pulso é feito em [Tauri 2](https://tauri.app/), com a lógica em Rust e a interface em HTML, CSS e JavaScript, sem framework.

```text
core/        pulso-core: leitura dos registros, cotas, sessões, WSL, assistente e integrações
src-tauri/   pulso: janela, bandeja, notificações, preferências e início com o sistema
src/ui/      interface (HTML, CSS e JavaScript puros)
bridge/      conector em Go, usado pelas integrações opcionais
scripts/     geração do conector, dos pacotes e das capturas de tela
docs/        documentação e capturas
```

Comandos básicos (pré-requisitos em [docs/BUILD.md](docs/BUILD.md)):

```sh
npm run bridge -- linux-x64 win32-x64   # gera os dois conectores, que o app embute
npm start                               # abre em modo de desenvolvimento (cargo tauri dev)
npm test                                # cargo test --workspace
npm run dist:linux                      # .deb e AppImage em target/release/bundle/
npm run dist:win                        # dist/Pulso.exe, gerado a partir do Linux ou do WSL
```

Antes de abrir um pull request, leia o [guia de contribuição](CONTRIBUTING.md).

## Documentação

| Documento | Conteúdo |
| --- | --- |
| [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) | Módulos, fluxo de dados, leitura incremental, WSL e integrações por dentro. |
| [docs/PRIVACY.md](docs/PRIVACY.md) | Tudo o que é lido e gravado, e como remover. |
| [docs/BUILD.md](docs/BUILD.md) | Ambiente, compilação, testes e geração dos pacotes. |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Como relatar problemas, propor mudanças e abrir pull requests. |
| [SECURITY.md](SECURITY.md) | Como relatar uma vulnerabilidade em sigilo. |
| [CHANGELOG.md](CHANGELOG.md) | Histórico de versões. |

## Licença

[MIT](LICENSE) © 2026 tiagomaker.

A fonte [Inter](https://rsms.me/inter/), embutida na interface, é distribuída sob a SIL Open Font License 1.1 ([`src/ui/assets/Inter-OFL.txt`](src/ui/assets/Inter-OFL.txt)).

Claude e Claude Code são marcas da Anthropic. Codex é marca da OpenAI. Gemini é marca do Google. O Pulso é um projeto independente, sem vínculo com essas empresas.
