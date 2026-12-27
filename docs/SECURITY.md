# Security

The bot runs text written by anyone on a server: leaving the sandbox, reading a secret or acting on Discord without the permission is a vulnerability.

Report it privately, never in a public issue, by an encrypted email to security@bonk-os.app. Give the version, the steps and the effect. Fetch the key and check its fingerprint before encrypting:

```bash
gpg --locate-keys security@bonk-os.app
gpg --fingerprint security@bonk-os.app
```

`A782 AC57 321A 862C 2ED8  F0FB 34F1 5332 E2A0 7A30`

The goals are an acknowledgment within 7 days, a first assessment within 30 days and disclosure with the fix within 90 days. They are goals, not commitments. The [full policy](https://docs.bonk-os.app/docs/SECURITY.html) covers every Bonk repository and service.

## Boundaries

| Boundary | Protection |
| :--- | :--- |
| Command to host | list of accepted commands, then `bubblewrap`: no network, host file or environment, limits on processor, memory, files and output |
| Discord to bot | Ed25519 signature and age of each request |
| GitHub to bot | HMAC SHA-256 signature of each event |
| Release to server | GPG signature of the hashes, then a rehearsal without Discord |
| Secrets | encrypted by `systemd-creds`, given to the service alone |
