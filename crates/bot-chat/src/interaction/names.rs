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

const NAMES: [Name; 25] = [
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
    public("tutorial"),
    public("stats"),
    private("help"),
    private("setup"),
    public("bonk"),
];

pub(super) fn named(shown: &str) -> Option<&'static Name> {
    NAMES.iter().find(|name| name.shown == shown)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use bot_knowledge::{Guides, Setup};
    use bot_simulation::Machines;
    use bot_text::Language;

    use super::*;

    #[test]
    fn every_command_sent_to_discord_is_answered() -> Result<(), Box<dyn std::error::Error>> {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let read = |name: &str| std::fs::read_to_string(data.join(name));
        let setup = Setup::parse(&read("packages.toml")?, &read("downloads.toml")?)?;
        let guides = Guides::parse(&read("guides.toml")?)?;
        let machines = Machines::load(&data.join("machines"))?;
        let settings = serde_json::from_value(serde_json::json!({
            "application": "1", "guild": "2", "site": "https://example.org", "owner": "nobody", "product": "Bonk",
            "repositories": ["Bonk"], "default_machine": "linux-laptop", "installable": true,
            "invite": "https://discord.gg/example",
            "channels": {"announcements": "3", "github_feed": "4", "contribute": "5", "bot_log": "6"},
            "roles": {"releases": "7"}
        }))?;
        let sent = crate::commands(&machines, &setup, &settings)?;
        for command in &sent.everywhere {
            let on_servers_only = command.name == "setup";
            let places = command.contexts.as_ref().map_or(0, Vec::len);
            let installs = command.integration_types.as_ref().map_or(0, Vec::len);
            let expected = if on_servers_only { (1, 1) } else { (3, 2) };
            assert_eq!((places, installs), expected, "{}", command.name);
        }
        let mut sent: Vec<&str> = sent
            .everywhere
            .iter()
            .chain(&sent.at_home)
            .map(|command| command.name.as_str())
            .collect();
        let mut known: Vec<&str> = NAMES.iter().map(|name| name.shown).collect();
        for language in Language::translated() {
            let has = |group: &str, id: &str| {
                let key = format!("data.{group}.{id}");
                assert!(language.get(&key).is_some(), "{} {key}", language.id());
            };
            for machine in machines.all() {
                has("machine", &machine.id);
                has("disks", &machine.id);
            }
            for guide in guides.all() {
                has("guide", &guide.id);
                has("about", &guide.id);
            }
            setup.cpus.keys().for_each(|id| has("cpu", id));
            setup.downloads.iter().for_each(|d| has("platform", &d.id));
            setup.packages.iter().for_each(|p| has("manager", &p.id));
        }
        sent.sort_unstable();
        known.sort_unstable();
        assert_eq!(sent, known);
        Ok(())
    }
}
