# Contributing to BonkDiscord

Issues and pull requests are written in English. An issue comes first for anything beyond a small fix. A pull request carries one logical change.

A rule is written once, in the crate that owns it. `bot-simulation`, `bot-knowledge`, `bot-github` and `bot-store` know nothing of Discord. A list, a choice or a help text is read from `bonk` or from `data/`, never copied into the code.

A new feature comes with the tests that prove it. A fixed bug keeps a test that failed before the fix. No test reaches the network.

## Setup

Install [rustup](https://rustup.rs), `jq` and `bubblewrap`. The script downloads the pinned `bonk`, builds the runner of the sandbox, and prints the variables the tests read:

```bash
eval "$(.github/scripts/tools.sh)"
```

## Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --release --locked -p bot-web --test service -- --ignored --nocapture --test-threads 1
cargo deny check
```

## Add a machine

A machine is one file, `data/machines/<system>/<name>.toml`: a title, a summary and the facts `bonk` reads on that system. Its identifier is `<system>-<name>`. The commands, the website and the tests find it by themselves.

## Accept a command

A command of Bonk is accepted or refused by one line of `crates/bot-simulation/src/policy.rs`. Error codes, help texts and the catalog follow the pinned version of Bonk without a change here.

Commits follow Conventional Commits, in lower case, with a scope: `fix(simulation): refuse an open quote`.

Contributions are accepted under the [MIT license](../LICENSE); a new source file opens with the two SPDX lines of the others. Conduct follows the [code of conduct](CODE_OF_CONDUCT.md). Security issues follow [SECURITY.md](SECURITY.md).
