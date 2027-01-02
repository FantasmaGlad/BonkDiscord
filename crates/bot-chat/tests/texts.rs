// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use bot_knowledge::Setup;
use bot_simulation::Machines;
use bot_text::{Language, keys};

type Outcome = Result<(), Box<dyn std::error::Error>>;

const SPOKEN: &str = "bot-text/src/lib.rs";
const DELIVERY: &str = "bot-chat/src/delivery.rs";
const BUILT: [(&str, &[&str]); 8] = [
    ("change", &["bot-catalog/src/change.rs"]),
    ("edition", &["bot-knowledge/src/setup.rs"]),
    ("ending", &["bot-simulation/src/simulator.rs"]),
    (
        "incident",
        &["bot-core/src/health.rs", "bot-chat/src/health.rs"],
    ),
    ("pause", &[DELIVERY]),
    ("reason", &["bot-simulation/src/policy.rs"]),
    ("severity", &["bot-knowledge/src/codes.rs"]),
    ("topic", &[DELIVERY]),
];
const CATALOG_CHANNELS: [&str; 4] = ["stable", "lts", "end_of_life", "archive"];

fn sources(folder: &Path, found: &mut String) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.is_dir() {
            sources(&path, found)?;
        } else {
            found.push_str(&std::fs::read_to_string(path)?);
        }
    }
    Ok(())
}

fn named(source: &str) -> BTreeSet<&str> {
    let quotes = |line: &&str| !line.contains("'\"'") && !line.contains("\\\"");
    let words = source
        .lines()
        .filter(quotes)
        .flat_map(|line| line.split('"').skip(1).step_by(2));
    words
        .filter(|word| !word.contains([' ', '/']) && !word.ends_with(".toml"))
        .collect()
}

fn read(path: &str) -> std::io::Result<String> {
    std::fs::read_to_string(crates().join(path))
}

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn described() -> Result<BTreeSet<String>, Box<dyn std::error::Error>> {
    let data = crates().join("../data");
    let text = |name: &str| std::fs::read_to_string(data.join(name));
    let setup = Setup::parse(&text("packages.toml")?, &text("downloads.toml")?)?;
    let machines = Machines::load(&data.join("machines"))?;
    let settings = serde_json::from_value(serde_json::json!({
        "application": "1", "guild": "2", "site": "https://example.org", "owner": "nobody", "product": "Bonk",
        "repositories": ["Bonk"], "default_machine": "linux-laptop", "installable": true,
        "invite": "https://discord.gg/example",
        "channels": {"announcements": "3", "github_feed": "4", "contribute": "5", "bot_log": "6"},
        "roles": {"releases": "7"}
    }))?;
    let sent = bot_chat::commands(&machines, &setup, &settings)?;
    let mut found = BTreeSet::new();
    for command in sent.everywhere.into_iter().chain(sent.at_home) {
        found.insert(command.description);
        found.extend(command.options.into_iter().map(|option| option.description));
    }
    Ok(found)
}

fn built() -> Result<BTreeSet<String>, Box<dyn std::error::Error>> {
    let mut found = BTreeSet::new();
    for (group, files) in BUILT {
        for file in files {
            let source = read(file)?;
            found.extend(named(&source).iter().map(|id| format!("{group}.{id}")));
        }
    }
    found.extend(CATALOG_CHANNELS.map(|id| format!("channel.{id}")));
    let spoken = read(SPOKEN)?;
    let spoken = named(&spoken).into_iter();
    let spoken = spoken.filter(|key| key.starts_with("format."));
    found.extend(spoken.map(str::to_owned));
    let described = described()?;
    let is_sent = |key: &&str| {
        let group = key.split_once('.').map(|(group, _)| group);
        matches!(group, Some("command" | "option"))
            && described.contains(Language::ENGLISH.text(key))
    };
    let sent = keys(Language::ENGLISH).into_iter().filter(is_sent);
    found.extend(sent.map(str::to_owned));
    Ok(found)
}

#[test]
fn every_text_is_used_and_every_text_used_exists() -> Outcome {
    let mut source = String::new();
    sources(&crates().join("bot-chat/src"), &mut source)?;
    let (used, built) = (named(&source), built()?);
    for key in keys(Language::ENGLISH) {
        let start = key.trim_end_matches(".one").trim_end_matches(".many");
        assert!(
            used.contains(start) || built.contains(start),
            "{key} is used nowhere"
        );
    }
    let groups: BTreeSet<&str> = keys(Language::ENGLISH)
        .into_iter()
        .filter_map(|key| Some(key.split_once('.')?.0))
        .collect();
    for word in used {
        let known = |key: &str| Language::ENGLISH.get(key).is_some();
        if let Some((group, rest)) = word.split_once('.')
            && groups.contains(group)
            && !rest.contains(['{', '.'])
        {
            assert!(
                known(word) || known(&format!("{word}.one")),
                "{word} has no text"
            );
        }
    }
    Ok(())
}
