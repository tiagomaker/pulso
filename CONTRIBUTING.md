# Como contribuir

Obrigado pelo interesse no Pulso. Este guia explica como relatar problemas, sugerir ideias e enviar código. Ele também descreve o que acontece com a sua contribuição depois que você a envia.

## Sumário

- [Antes de começar](#antes-de-começar)
- [Relatar um problema](#relatar-um-problema)
- [Sugerir uma ideia](#sugerir-uma-ideia)
- [Enviar um pull request](#enviar-um-pull-request)
- [Regras do projeto](#regras-do-projeto)
- [Estilo de código](#estilo-de-código)
- [Como a revisão funciona](#como-a-revisão-funciona)
- [Versões](#versões)

## Antes de começar

- Leia o [Código de Conduta](CODE_OF_CONDUCT.md). Ele vale para issues, pull requests e discussões.
- **Vulnerabilidades não vão em issue pública.** Siga o [SECURITY.md](SECURITY.md).
- Para entender o código, comece pelo [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Para compilar, veja o [docs/BUILD.md](docs/BUILD.md).

## Relatar um problema

1. Procure nas [issues](https://github.com/tiagomaker/pulso/issues?q=is%3Aissue) se alguém já relatou o mesmo problema. Se sim, deixe um 👍 ou acrescente informações novas.
2. Abra uma issue com o modelo **Relatar um problema** e preencha:
   - a versão do Pulso (no Windows: botão direito no `Pulso.exe` → Propriedades → Detalhes; no Linux: o nome do AppImage ou `apt show pulso`);
   - o sistema (Windows 10/11 ou a sua distribuição Linux) e, se for o caso, a distro do WSL;
   - quais agentes você usa e onde eles estão instalados;
   - os passos para reproduzir, o que você esperava e o que aconteceu.

> [!CAUTION]
> **Não cole trechos dos seus logs** (`.jsonl`, `settings.json`, `hooks.json`) sem revisar antes. Eles podem ter código, caminhos, nomes de projetos ou credenciais. Se o problema depender do formato de um log, escreva um exemplo mínimo com dados inventados.

## Sugerir uma ideia

Use o modelo **Sugerir uma melhoria**. Conte primeiro **qual problema** você quer resolver e só depois a solução. Isso ajuda a achar a melhor forma de resolver.

Mudanças grandes, como um novo agente, um novo modo de janela ou uma nova integração, devem ser **discutidas numa issue antes** de virar código. Assim ninguém perde tempo com um pull request que não pode ser aceito.

## Enviar um pull request

1. **Faça um fork** do repositório e crie uma branch a partir de `main`:

   ```bash
   git switch -c corrige-cota-codex
   ```

2. **Prepare o ambiente** seguindo o [docs/BUILD.md](docs/BUILD.md). O primeiro passo é sempre compilar a ponte:

   ```bash
   npm run bridge -- linux-x64 win32-x64
   ```

3. **Faça a mudança.** Mantenha o pull request pequeno e focado em um assunto só.
4. **Adicione ou ajuste testes.** Toda correção de leitura de log precisa de um teste em `core/tests/` que falhava antes da correção.
5. **Rode as verificações** (as mesmas da CI):

   ```bash
   cargo fmt --all
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   (cd bridge && go vet ./...)
   ```

6. **Atualize a documentação** que a sua mudança afeta:
   - `README.md` para algo que o usuário vê;
   - `docs/ARCHITECTURE.md` para algo interno;
   - `docs/PRIVACY.md` para qualquer arquivo novo lido ou gravado;
   - a seção `[Não lançado]` do `CHANGELOG.md`.

   Se a interface mudou, gere as capturas de novo (`node scripts/screenshots.cjs`).
7. **Abra o pull request** contra `main` e preencha o modelo.

### Mensagens de commit

Escreva frases curtas, no imperativo, em português ou inglês, explicando **o que** muda. O **porquê** vai no corpo, quando não for óbvio:

```text
Corrige a janela de 7 dias do Codex após a renovação

O Codex passou a gravar resets_in_seconds em vez de resets_at.
```

## Regras do projeto

Estas regras definem o que o Pulso é. Um pull request que quebre uma delas não é aceito, mesmo que o código esteja bom:

1. **Sem rede.** O Pulso não faz conexões de rede: nada de telemetria, atualização automática, fontes ou scripts externos. A CSP da janela bloqueia conexões externas, e ela não deve ser afrouxada.
2. **Logs só para leitura.** O Pulso nunca altera os históricos dos agentes. Ele só grava fora da própria pasta quando o usuário ativa uma opção, e cada gravação precisa estar documentada em [docs/PRIVACY.md](docs/PRIVACY.md) e ser reversível.
3. **Nada de conteúdo nas notificações.** Elas mostram só o estado e o nome do agente.
4. **Respeitar o "Ocultar projetos".** Qualquer texto novo que venha de um log precisa sumir quando essa opção estiver ligada.
5. **Não atrapalhar o usuário.** Nenhuma janela pode roubar o foco, e a faixa da barra de tarefas continua sumindo em tela cheia.
6. **Ferramentas do sistema só quando preciso.** O Pulso só roda `wsl.exe`, `reg.exe` e afins quando isso é necessário, sempre com janela oculta e tempo limite. Uma distro WSL só é ligada quando o usuário clica.
7. **Portátil.** O Pulso continua sendo um arquivo só, sem instalador obrigatório e sem dependências em tempo de execução além do sistema.
8. **Testes sem tocar em dados reais.** Os testes usam pastas temporárias, e as capturas de tela usam dados fictícios.

## Estilo de código

| Parte | Convenção |
| --- | --- |
| Rust | `cargo fmt` e `cargo clippy -D warnings` sem avisos. Identificadores e comentários em inglês. Nada de `unwrap()` em caminho de produção que lê arquivo do usuário. Logs malformados devem ser ignorados, nunca derrubar o app. |
| Interface (`src/ui/`) | HTML, CSS e JavaScript puros, sem framework, bundler ou dependências. Textos visíveis em português do Brasil. Ícones como arquivos locais (a CSP proíbe `data:` em `img-src`). |
| Go (`bridge/`) | `gofmt` e `go vet` limpos. Só a biblioteca padrão. A ponte precisa terminar rápido e **nunca** pode impedir o agente de seguir, nem quando der erro. |
| Scripts | Node sem dependências obrigatórias. Bash com `set -euo pipefail`. |

Comentários explicam o **porquê**, não o que o código já diz.

## Como a revisão funciona

- A branch `main` é protegida: **nada entra sem a aprovação do mantenedor**, e o histórico não pode ser reescrito nem apagado.
- A CI precisa passar. Em pull requests de quem contribui pela primeira vez, a CI só roda depois que o mantenedor libera a execução. Isso é normal e serve para proteger o repositório.
- Se um commit novo for enviado depois da aprovação, a aprovação é descartada e o pull request precisa ser revisado de novo.
- Os pull requests aprovados entram com *squash merge*: um commit por pull request em `main`.
- O tempo de resposta varia, porque o projeto é mantido de forma voluntária. Se passar uma semana sem resposta, comente no pull request.

Ao enviar uma contribuição, você concorda que ela será distribuída sob a [licença MIT](LICENSE) do projeto.

## Versões

O Pulso segue o [Versionamento Semântico](https://semver.org/lang/pt-BR/). A versão aparece em três lugares, que precisam ser atualizados juntos:

- `Cargo.toml`, em `workspace.package.version`;
- `src-tauri/tauri.conf.json`;
- `package.json`.

As versões publicadas ficam em [Releases](https://github.com/tiagomaker/pulso/releases), com os executáveis, as somas SHA-256 e as atestações de procedência.

### Como uma versão é publicada

Este passo é feito só pelo mantenedor:

1. Atualizar a versão nos três arquivos acima e mover as entradas de `[Não lançado]` para uma seção nova no `CHANGELOG.md`.
2. Fazer o merge dessas mudanças em `main`.
3. Criar e enviar a tag: `git tag v0.2.1 && git push origin v0.2.1`.
4. O workflow [Release](.github/workflows/release.yml) confere se a tag, as três versões e o `CHANGELOG.md` batem. Depois compila o `Pulso.exe` no Windows e o AppImage e o `.deb` no Linux, abre o `Pulso.exe` para ver se ele inicia, gera o `SHA256SUMS.txt` e as atestações, e cria o release como **rascunho**.
5. O mantenedor revisa o rascunho e clica em **Publish release**.
