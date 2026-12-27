// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeSet;
use std::path::Path;

use bot_text::{Language, keys};

type Outcome = Result<(), Box<dyn std::error::Error>>;

const BUILT: [&str; 11] = [
    "format.",
    "incident.",
    "pause.",
    "topic.",
    "edition.",
    "change.",
    "channel.",
    "command.",
    "compare.",
    "option.",
    "reason.",
];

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

#[test]
fn every_text_is_used_and_every_text_used_exists() -> Outcome {
    let mut source = String::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut source,
    )?;
    let used = named(&source);
    for key in keys(Language::ENGLISH) {
        let start = key.trim_end_matches(".one").trim_end_matches(".many");
        let built = BUILT.iter().any(|group| key.starts_with(group));
        assert!(built || used.contains(start), "{key} is used nowhere");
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
