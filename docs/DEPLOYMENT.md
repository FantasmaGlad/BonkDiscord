# Deployment

The package runs on Debian 13, x86_64. The service listens on the loopback address only; a tunnel or a reverse proxy publishes it with TLS.

## Secrets

Each secret is read from standard input and encrypted for this host:

```bash
sudo install -d -m 700 /etc/credstore.encrypted
sudo systemd-creds encrypt --name=discord-token - \
  /etc/credstore.encrypted/bonk-discord.discord-token
```

| Name | Content |
| :--- | :--- |
| `discord-token` | token of the bot |
| `github-webhook` | secret shared with the GitHub webhooks |
| `github-token` | token that reads the releases of this repository |
| `alert-url` | Discord webhook that receives failures and updates |

## Configuration

`/etc/bonk-discord/config.toml` follows `/usr/share/doc/bonk-discord/config.example.toml`. It holds the public key of the application and the identifiers of the server, its channels and its roles.

On a host whose IPv6 is blocked, such as by a VPN that carries IPv4 only, the service is kept to IPv4 with `systemctl edit bonk-discord`:

```ini
[Service]
RestrictAddressFamilies=
RestrictAddressFamilies=AF_INET AF_UNIX AF_NETLINK
```

## Install

```bash
sudo apt install ./bonk-discord_<version>_amd64.deb
sudo systemctl start bonk-discord-update.timer bonk-discord-watch.timer
```

The address `/interactions` of the published site is set as the interactions endpoint of the Discord application, and `/github` as the address of the GitHub webhooks, for issues, pull requests and releases.

## Operation

| Unit | Role |
| :--- | :--- |
| `bonk-discord.service` | the bot, which first rehearses a simulation on each machine, inside its own restrictions |
| `bonk-discord-update.timer` | every 15 minutes, installs a newer signed release |
| `bonk-discord-watch.timer` | every minute, reports a bot that does not answer |

An update is refused, and the installed version kept, when the signature or hash is wrong or when the rehearsal fails. A version that does not answer after its installation is replaced by the previous one and is not tried again.

```bash
journalctl -u bonk-discord -u bonk-discord-update
curl -s http://127.0.0.1:8787/ping
```

## Release

A release is a signed tag `vX.Y.Z` on `main` that names the version of `Cargo.toml`. The workflow `release` runs the checks again, builds the package, signs its hashes and prepares a draft. Publishing the draft makes it available to the server.
