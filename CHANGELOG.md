# Histórico de versões

Todas as mudanças relevantes do Pulso ficam registradas aqui.

O formato segue o [Keep a Changelog](https://keepachangelog.com/pt-BR/1.1.0/) e as versões seguem o [Versionamento Semântico](https://semver.org/lang/pt-BR/).

## [Não lançado]

## [0.2.0] - 2026-11-30

Primeira versão pública.

### Adicionado

- **Monitor** de tokens, cotas e sessões do Claude Code, do Codex e do Gemini CLI, lido direto dos registros que os agentes gravam no disco.
- **Cotas** das janelas de 5 horas e de 7 dias do Claude Code e do Codex, com o horário de renovação.
- **Atividade** das sessões: trabalhando, aguardando aprovação ou resposta, concluídas e com erro.
- **Notificações do sistema** quando uma sessão pede atenção, termina ou encontra um erro. Elas mostram só o estado e o nome do agente.
- **WSL no Windows:** soma as sessões das distros em execução, sem nunca ligar uma distro por conta própria.
- **Modo discreto:** janela compacta com um carrossel dos cartões de consumo. Você escolhe quais aparecem.
- **Modo barra de tarefas:** uma faixa fina sobre a barra de tarefas que não rouba o foco e some quando um app está em tela cheia.
- **Assistente de configuração:** procura as IAs instaladas (CLI, extensões de editor, app de desktop e WSL) e explica o resultado em linguagem simples.
- **Integrações opcionais:**
  - limites do Claude Code pela linha de status, mantendo a linha de status que você já tinha;
  - aprovações do Codex por hook.
- **Iniciar com o sistema** no Windows e no Linux.
- **Ocultar projetos**, que esconde nomes de pastas e trechos de mensagens.
- Pacotes **portáteis:** `Pulso.exe` (Windows 10/11), AppImage e `.deb` (Linux x64).

[Não lançado]: https://github.com/tiagomaker/pulso/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/tiagomaker/pulso/releases/tag/v0.2.0
