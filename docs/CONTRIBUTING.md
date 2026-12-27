# Contributing

Issues and pull requests are written in English. An issue comes first for anything beyond a small fix. A pull request carries one logical change, with the tests that prove it; no test reaches the network.

The checks need [rustup](https://rustup.rs), `jq` and `bubblewrap`:

```bash
eval "$(.github/scripts/tools.sh)"
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Commits follow Conventional Commits, in lower case, with a scope: `fix(simulation): refuse an open quote`. Contributions are accepted under the [MIT license](../LICENSE). Vulnerabilities: [SECURITY.md](SECURITY.md).
