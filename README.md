<p align="center">
  <img src="docs/bonk.png" width="96" height="96" alt="Bonk">
</p>

<h1 align="center">BonkDiscord</h1>

<p align="center">
  The Discord bot of Bonk. It runs the commands of Bonk on simulated machines and explains its error codes.
</p>

<p align="center">
  <a href="https://discord.bonk-os.app">discord.bonk-os.app</a>,
  <a href="https://discord.bonk-os.app/cli">Commands</a>,
  <a href="https://bonk-os.app">Bonk</a>
</p>

## Commands

| Command | Result |
| :--- | :--- |
| `/run` | the output and exit code of a `bonk` command on a simulated machine |
| `/machines` | the simulated machines and the files they hold |
| `/explain` | the causes, exit code and remedy of an error code |
| `/image`, `/find`, `/compare`, `/recommend` | the images of the signed catalog |
| `/hash` | a SHA-256 hash, or a file of them, checked against the catalog |
| `/follow`, `/unfollow` | a private message when a system of the catalog changes |
| `/release`, `/install` | the latest release, the install command of a system |
| `/issue` | an issue or a pull request of a Bonk repository |
| `/report` | the summary of a `bonk diagnose` report, shown to its author alone |
| `/bonk` | a member is bonked |

A mention runs a command too: `@Bonk list --all`, or `@Bonk windows-laptop list --all`. On a message, the menu Apps runs its commands or explains its error codes. Moderators have `/warn`, `/timeout`, `/kick`, `/ban` and `/purge`.

## Simulation

The bot starts the published `bonk` program, whose version and hash are pinned in [`.github/bonk.json`](.github/bonk.json). A machine is a file of [`data/machines`](data/machines), replayed by `bonk --fixture`. Each script runs in a sandbox of its own: no network, no file of the host, no environment, and limits on time, memory and output. The accepted commands are listed in [`policy.rs`](crates/bot-simulation/src/policy.rs).

## Structure

| Crate | Role |
| :--- | :--- |
| `bot-runner` | the only program of the bot inside the sandbox |
| `bot-simulation` | machines, accepted commands, sandbox, results kept in memory |
| `bot-catalog` | the signed catalog: search, hashes, changes between two publications |
| `bot-knowledge` | error codes, help and reports, read from `bonk` |
| `bot-github` | signed webhooks, issues, pull requests, releases |
| `bot-store` | anonymous counters in SQLite, written in batches |
| `bot-chat` | commands, answers, moderation, contribution forum |
| `bot-web` | Discord and GitHub webhooks, status, reference, legal pages |
| `bonk-discord` | configuration, assembly, rehearsal before a deployment |

## Install

The package of each release installs on Debian 13, x86_64. A timer then installs each new release after it checks its signature and rehearses it, and goes back to the previous one if the new one does not answer: [DEPLOYMENT.md](docs/DEPLOYMENT.md).

## License

MIT: [LICENSE](LICENSE). The name and logo of Bonk are reserved.

Report a vulnerability as described in [SECURITY.md](docs/SECURITY.md). Contributions: [CONTRIBUTING.md](docs/CONTRIBUTING.md). Conduct: [CODE_OF_CONDUCT.md](docs/CODE_OF_CONDUCT.md).
