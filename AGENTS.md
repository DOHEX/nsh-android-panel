# AGENTS.md

`nsh-android-panel` is an [nshm](https://nsh.dev/docs/nshm.md): a Rust crate providing a transparent overlay panel Activity with cross-window blur for Native Shell (NSH) Android apps.

## Commands

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Agent skills

### Issue tracker

Issues and specs live as GitHub issues on `DOHEX/nsh-android-panel` (via `gh` CLI; PRs as a request surface: no). See `docs/agents/issue-tracker.md`.

### Triage labels

Default five-role vocabulary (`needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`). See `docs/agents/triage-labels.md`.

### Domain docs

Single-context repo (`GLOSSARY.md` and `docs/adr/` at the repo root). See `docs/agents/domain.md`.
