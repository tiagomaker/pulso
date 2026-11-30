## O que muda

<!-- Descreva a mudança e o motivo. Se resolve uma issue, escreva "Resolve #123". -->

## Como foi testado

<!-- Testes automáticos novos ou ajustados, e o que você conferiu no app (sistema, agentes, modo da janela). -->

## Checklist

- [ ] Li o [CONTRIBUTING.md](https://github.com/tiagomaker/pulso/blob/main/CONTRIBUTING.md) e a mudança respeita as [regras do projeto](https://github.com/tiagomaker/pulso/blob/main/CONTRIBUTING.md#regras-do-projeto).
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e `go vet ./...` (em `bridge/`) passam.
- [ ] Adicionei ou ajustei testes para o comportamento novo.
- [ ] Atualizei a documentação afetada (`README.md`, `docs/ARCHITECTURE.md` ou `docs/PRIVACY.md`).
- [ ] Adicionei uma linha em `[Não lançado]` no `CHANGELOG.md`.
- [ ] Se a interface mudou, gerei as capturas de novo e anexei aqui um antes/depois.
- [ ] Não há dados pessoais, caminhos da minha máquina nem trechos de logs reais no código, nos testes ou nas imagens.
