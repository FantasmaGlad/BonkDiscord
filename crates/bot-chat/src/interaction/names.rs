// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

pub(super) struct Name {
    pub(super) shown: &'static str,
    pub(super) counted: &'static str,
    pub(super) private: bool,
}

const fn public(shown: &'static str) -> Name {
    Name {
        shown,
        counted: shown,
        private: false,
    }
}

const fn private(shown: &'static str) -> Name {
    Name {
        private: true,
        ..public(shown)
    }
}

const fn like(counted: &'static str, name: Name) -> Name {
    Name { counted, ..name }
}

const NAMES: [Name; 22] = [
    public("run"),
    like("run", public("Run with Bonk")),
    public("machines"),
    public("explain"),
    like("explain", private("Explain error codes")),
    public("image"),
    public("find"),
    public("hash"),
    like("hash", private("Check hashes")),
    public("compare"),
    private("recommend"),
    private("follow"),
    like("follow", private("unfollow")),
    public("release"),
    public("download"),
    public("packages"),
    public("issue"),
    private("diagnose"),
    public("invite"),
    public("add"),
    private("help"),
    public("bonk"),
];

pub(super) fn named(shown: &str) -> Option<&'static Name> {
    NAMES.iter().find(|name| name.shown == shown)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use bot_knowledge::Setup;
    use bot_simulation::Machines;
    use bot_text::Language::French;

    use super::*;

    #[test]
    fn every_command_sent_to_discord_is_answered() -> Result<(), Box<dyn std::error::Error>> {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let read = |name: &str| std::fs::read_to_string(data.join(name));
        let setup = Setup::parse(&read("packages.toml")?, &read("downloads.toml")?)?;
        let machines = Machines::load(&data.join("machines"))?;
        let settings = serde_json::from_value(serde_json::json!({
            "application": "1", "guild": "2", "site": "https://example.org", "owner": "nobody", "product": "Bonk",
            "repositories": ["Bonk"], "default_machine": "linux-laptop", "installable": true,
            "invite": "https://discord.gg/example",
            "channels": {"announcements": "3", "github_feed": "4", "contribute": "5", "bot_log": "6"},
            "roles": {"releases": "7"}
        }))?;
        let sent = crate::commands(&machines, &setup, &settings)?;
        let mut sent: Vec<&str> = sent.iter().map(|command| command.name.as_str()).collect();
        let mut known: Vec<&str> = NAMES.iter().map(|name| name.shown).collect();
        for machine in machines.all() {
            assert!(
                French
                    .get(&format!("data.machine.{}", machine.id))
                    .is_some()
            );
            assert!(French.get(&format!("data.disks.{}", machine.id)).is_some());
        }
        for (group, ids) in [
            ("cpu", setup.cpus.keys().collect::<Vec<_>>()),
            ("platform", setup.downloads.iter().map(|d| &d.id).collect()),
            ("manager", setup.packages.iter().map(|p| &p.id).collect()),
        ] {
            for id in ids {
                assert!(
                    French.get(&format!("data.{group}.{id}")).is_some(),
                    "{group} {id}"
                );
            }
        }
        sent.sort_unstable();
        known.sort_unstable();
        assert_eq!(sent, known);
        Ok(())
    }
}
