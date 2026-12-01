## What changes

<!-- Describe the change and why. If it resolves an issue, write "Resolves #123". -->

## How it was tested

<!-- New or adjusted automated tests, and what you checked in the app (system, agents, window mode). -->

## Checklist

- [ ] I read [CONTRIBUTING.md](https://github.com/tiagomaker/pulso/blob/main/CONTRIBUTING.md) and the change follows the [project rules](https://github.com/tiagomaker/pulso/blob/main/CONTRIBUTING.md#project-rules).
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `go vet ./...` (in `bridge/`) pass.
- [ ] I added or adjusted tests for the new behavior.
- [ ] I updated the affected documentation (`README.md`, `docs/ARCHITECTURE.md` or `docs/PRIVACY.md`).
- [ ] I added a line under `[Unreleased]` in `CHANGELOG.md`.
- [ ] If the interface changed, I regenerated the screenshots and attached a before/after here.
- [ ] There is no personal data, no path from my machine and no excerpt from real logs in the code, tests or images.
