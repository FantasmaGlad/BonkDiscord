<p align="center">
  <img src="docs/bonk.png" width="96" height="96" alt="Bonk">
</p>

<h1 align="center">BonkDiscord</h1>

<p align="center">
  The Bonk Discord bot. It runs Bonk commands on simulated machines, searches the signed catalog and explains error codes.
</p>

<p align="center">
  <a href="https://discord.com/oauth2/authorize?client_id=1586737515727949866"><b>Add the bot</b></a>,
  <a href="https://discord.bonk-os.app/join/"><b>Join the server</b></a>,
  <a href="https://discord.bonk-os.app/">Website</a>,
  <a href="https://discord.bonk-os.app/discord/">Bot commands</a>,
  <a href="https://discord.bonk-os.app/developers/">API and feeds</a>,
  <a href="https://bonk-os.app">Bonk</a>
</p>

<p align="center">
  <img src="docs/icons/gitlab.svg" width="16" height="16" valign="middle" alt="GitLab">&nbsp;Backup copy: <a href="https://gitlab.com/FantasmaGlad/BonkDiscord">gitlab.com/FantasmaGlad/BonkDiscord</a>
</p>

<p align="center">
  <a href="https://discord.bonk-os.app/join/"><img src="https://img.shields.io/badge/Discord-Join%20the%20server-5865F2?logo=discord&logoColor=white" alt="Join the Discord server"></a>
  <a href="https://github.com/FantasmaGlad/BonkDiscord/actions/workflows/ci.yml"><img src="https://github.com/FantasmaGlad/BonkDiscord/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://discord.bonk-os.app/"><img src="https://bot.bonk-os.app/badge.svg" alt="Bot: active"></a>
  <a href="https://discord.bonk-os.app/"><img src="https://bot.bonk-os.app/badge/servers.svg" alt="Servers"></a>
  <a href="https://discord.bonk-os.app/usage/"><img src="https://bot.bonk-os.app/badge/commands.svg" alt="Commands, all time"></a>
</p>

## Use

The bot is added to a server or to an account, and answers in French or English after the language of each member. On a server, `/setup` chooses what it announces: changes of the signed catalog for the systems picked, releases of Bonk, outages of the bot.

On the Bonk server, it explains the error codes written in the help channels, keeps one post for each open issue, which a member claims for 14 days when it is labeled `important`, and lists the guides of [bonk-os.app](https://bonk-os.app/docs/).

The bot answers at [bot.bonk-os.app](https://bot.bonk-os.app/api): commands of Discord, events of GitHub, read-only JSON, Atom feeds and badges. The pages of [discord.bonk-os.app](https://discord.bonk-os.app/) are built from that JSON by [BonkDiscordWeb](https://github.com/FantasmaGlad/BonkDiscordWeb).

## Download

| Platform | x86_64 | ARM64 |
| :--- | :--- | :--- |
| <img src="docs/icons/debian.svg" width="20" height="20" valign="middle" alt="debian">&nbsp;**Debian&nbsp;13** | [`.deb`](https://github.com/FantasmaGlad/BonkDiscord/releases/latest/download/bonk-discord_amd64.deb) | [`.deb`](https://github.com/FantasmaGlad/BonkDiscord/releases/latest/download/bonk-discord_arm64.deb) |

The package installs a systemd service, set in `/etc/bonk-discord/config.toml` after the example of `/usr/share/doc/bonk-discord/`.

Each release lists its hashes in `SHA256SUMS`, signed by the [release key](docs/security/bonk-discord-release-key.asc), whose fingerprint is `9AF5 75B7 5AC3 6082 D9AF  ACB2 829E 2728 62B1 68CF`.

## License

MIT: [LICENSE](LICENSE). The name and logo of Bonk are reserved.

Report a vulnerability as described in [SECURITY.md](docs/SECURITY.md). Contributions: [CONTRIBUTING.md](docs/CONTRIBUTING.md). Conduct: [CODE_OF_CONDUCT.md](docs/CODE_OF_CONDUCT.md).

## Related

| Repository | Website | Content |
| :--- | :--- | :--- |
| <img src="docs/bonk.png" width="20" height="20" valign="middle" alt="Bonk">&nbsp;**[Bonk](https://github.com/FantasmaGlad/Bonk)** |  | application |
| <img src="docs/bonk.png" width="20" height="20" valign="middle" alt="BonkWeb">&nbsp;**[BonkWeb](https://github.com/FantasmaGlad/BonkWeb)** | [bonk-os.app](https://bonk-os.app) | website |
| <img src="docs/bonk.png" width="20" height="20" valign="middle" alt="bonk-catalog">&nbsp;**[bonk-catalog](https://github.com/FantasmaGlad/bonk-catalog)** | [catalog.bonk-os.app](https://catalog.bonk-os.app) | image catalog |
| <img src="docs/icons/linux.svg" width="20" height="20" valign="middle" alt="bonk-packages">&nbsp;**[bonk-packages](https://github.com/FantasmaGlad/bonk-packages)** | [packages.bonk-os.app](https://packages.bonk-os.app) | package repositories |
| <img src="docs/icons/homebrew.svg" width="20" height="20" valign="middle" alt="homebrew-bonk">&nbsp;**[homebrew-bonk](https://github.com/FantasmaGlad/homebrew-bonk)** | [packages.bonk-os.app](https://packages.bonk-os.app/#homebrew) | Homebrew tap |
| <img src="docs/icons/gentoo.svg" width="20" height="20" valign="middle" alt="bonk-overlay">&nbsp;**[bonk-overlay](https://github.com/FantasmaGlad/bonk-overlay)** | [packages.bonk-os.app](https://packages.bonk-os.app/#portage) | Gentoo overlay |
| <img src="docs/bonk.png" width="20" height="20" valign="middle" alt="bonk-security">&nbsp;**[bonk-security](https://github.com/FantasmaGlad/bonk-security)** | [security.bonk-os.app](https://security.bonk-os.app) | security site |
| <img src="docs/icons/bonk-collaboration.png" width="20" height="20" valign="middle" alt="bonk-collaboration">&nbsp;**[bonk-collaboration](https://github.com/FantasmaGlad/bonk-collaboration)** | [docs.bonk-os.app](https://docs.bonk-os.app) | project documentation |
| <img src="docs/icons/discord.svg" width="20" height="20" valign="middle" alt="BonkDiscord">&nbsp;**[BonkDiscord](https://github.com/FantasmaGlad/BonkDiscord)** | [bot.bonk-os.app](https://bot.bonk-os.app/api) | Discord bot |
| <img src="docs/icons/discord.svg" width="20" height="20" valign="middle" alt="BonkDiscordWeb">&nbsp;**[BonkDiscordWeb](https://github.com/FantasmaGlad/BonkDiscordWeb)** | [discord.bonk-os.app](https://discord.bonk-os.app) | website of the Discord bot |
