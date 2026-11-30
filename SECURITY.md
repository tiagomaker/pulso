# Política de segurança

## Versões com suporte

Só a versão mais recente recebe correções de segurança.

| Versão | Suporte |
| --- | --- |
| 0.2.x | ✅ |
| < 0.2 | ❌ |

## Como relatar uma vulnerabilidade

> [!IMPORTANT]
> **Não abra uma issue pública** para relatar uma falha de segurança. Uma issue pública expõe o problema antes de existir uma correção.

Use o relato privado do GitHub:

1. Abra a aba [**Security**](https://github.com/tiagomaker/pulso/security) do repositório.
2. Clique em [**Report a vulnerability**](https://github.com/tiagomaker/pulso/security/advisories/new).
3. Descreva o problema. Inclua:
   - a versão do Pulso e o sistema (Windows, Linux ou WSL);
   - os passos para reproduzir;
   - o impacto: o que alguém conseguiria fazer explorando a falha;
   - se tiver, uma sugestão de correção.

Só você e o mantenedor veem o relato.

## O que esperar

| Etapa | Prazo |
| --- | --- |
| Confirmação de recebimento | até 7 dias |
| Avaliação inicial (se é uma vulnerabilidade e qual a gravidade) | até 14 dias |
| Correção e nova versão | depende da gravidade; as graves têm prioridade sobre todo o resto |

O projeto é mantido de forma voluntária, então os prazos são uma meta, não uma garantia. Você vai receber notícias do andamento pelo próprio relato.

Quando a correção sair, o problema é publicado como *security advisory* no GitHub e no [CHANGELOG.md](CHANGELOG.md). Quem relatou recebe o crédito, se quiser.

Pedimos que você não divulgue a falha publicamente antes da correção ser publicada.

## Escopo

Pontos sensíveis, que nos interessam em especial:

- **A ponte (`pulso-bridge`).** Ela é executada pelo Claude Code e pelo Codex com os dados que eles enviam. Falhas na leitura dessa entrada, ou na gravação de `limits.json` e dos arquivos de aprovação, estão no escopo.
- **As integrações.** O Pulso altera `~/.claude/settings.json` e `~/.codex/hooks.json`. Qualquer caso em que ele grave algo diferente do documentado, perca a configuração do usuário ou deixe uma ponte com permissões amplas demais está no escopo.
- **A janela.** Qualquer forma de fazer a interface carregar conteúdo externo, executar script injetado a partir de um log ou contornar a CSP.
- **Vazamento de dados.** Conteúdo de conversas ou nomes de projetos aparecendo em notificações ou com **Ocultar projetos** ligado. Ou qualquer conexão de rede feita pelo Pulso.
- **Comandos do sistema.** Execução de `wsl.exe`, `reg.exe` ou outro programa com argumentos controlados por terceiros.

Fora do escopo:

- Falhas no Claude Code, no Codex, no Gemini CLI, no WebView2 ou no WebKitGTK. Relate diretamente aos responsáveis por eles.
- Ataques que já exigem acesso total à conta do usuário. Quem pode alterar `~/.claude` ou `~/.codex` já tem controle sobre os próprios agentes.
- Avisos do SmartScreen ou do antivírus porque o executável não tem assinatura digital.

## Como o Pulso reduz riscos

O [docs/PRIVACY.md](docs/PRIVACY.md) lista tudo o que o app lê, grava e executa. Em resumo:

- O Pulso não faz conexões de rede, e a CSP da janela é `default-src 'none'`, liberando só os recursos locais necessários.
- Os históricos dos agentes são abertos só para leitura.
- Os arquivos de configuração são lidos de novo logo antes de cada gravação, e a permissão original é mantida.
- Os programas do sistema rodam com argumentos fixos, sem passar por um shell.
- Os executáveis publicados são compilados pelo [GitHub Actions](.github/workflows/release.yml) a partir do código deste repositório, nunca na máquina de alguém.

## Como conferir um executável

Cada release traz um `SHA256SUMS.txt` e uma **atestação de procedência** assinada pelo GitHub. A atestação liga cada arquivo ao commit e à execução do workflow que o gerou.

**Soma SHA-256**, para saber se o arquivo chegou inteiro:

```bash
# Linux, na pasta onde estão os arquivos baixados
sha256sum -c SHA256SUMS.txt --ignore-missing
```

```powershell
# Windows: compare o resultado com a linha do Pulso.exe no SHA256SUMS.txt
Get-FileHash .\Pulso.exe -Algorithm SHA256
```

**Procedência**, para saber se o arquivo saiu mesmo deste repositório (precisa do [GitHub CLI](https://cli.github.com)):

```bash
gh attestation verify Pulso.exe -R tiagomaker/pulso
```

Se a verificação falhar, não abra o arquivo. Relate o caso pelo canal privado descrito acima.
