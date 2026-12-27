// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_catalog::{Field, Wish};
use twilight_model::channel::message::component::SelectMenuOption;

use super::image::{NOT_LOADED, facts};
use crate::bot::Bot;
use crate::reply::Reply;

const SUGGESTED: usize = 3;
const PROCESSORS: usize = 5;
const MEMORY: [(&str, &str); 5] = [
    ("2 GB", "2"),
    ("4 GB", "4"),
    ("8 GB", "8"),
    ("16 GB or more", "16"),
    ("I don't know", "0"),
];

pub(super) fn start(bot: &Bot) -> Reply {
    let uses = bot.knowledge.catalog().values(Field::Usage, "");
    if uses.is_empty() {
        return Reply::private(NOT_LOADED);
    }
    let choices = uses.into_iter().map(|(label, value)| SelectMenuOption {
        default: false,
        description: None,
        emoji: None,
        label,
        value,
    });
    Reply::private("**What will the computer be used for?**").choose(
        "pick:",
        "Choose a use",
        choices.collect(),
    )
}

pub(super) fn next(bot: &Bot, state: &str, chosen: Option<&str>) -> Reply {
    let answers: Vec<&str> = match chosen {
        Some(usage) => vec![usage],
        None => state.split('|').collect(),
    };
    match answers[..] {
        [usage] => processor(bot, usage),
        [_, _] => ask(
            "**How much memory does the computer have?**",
            state,
            MEMORY.map(|(label, value)| (label.to_owned(), value.to_owned())),
        ),
        [_, _, _] => ask(
            "**Is this the first system you install?**",
            state,
            [("Yes", "y"), ("No", "n")].map(|(label, value)| (label.to_owned(), value.to_owned())),
        ),
        [usage, arch, memory, first] => suggest(
            bot,
            &Wish {
                usage: usage.to_owned(),
                arch: arch.to_owned(),
                memory_gb: memory.parse().ok().filter(|gb| *gb > 0),
                first_time: first == "y",
            },
        ),
        _ => Reply::private("This choice has expired. Run `/recommend` again."),
    }
}

fn ask(question: &str, state: &str, answers: impl IntoIterator<Item = (String, String)>) -> Reply {
    let question = Reply::private(question);
    answers.into_iter().fold(question, |reply, (label, value)| {
        reply.action(&label, format!("pick:{state}|{value}"))
    })
}

fn processor(bot: &Bot, usage: &str) -> Reply {
    let known = bot.knowledge.catalog().values(Field::Arch, "");
    ask(
        "**Which processor?**\n`x86_64` is most PCs. `aarch64` is ARM64, such as a Raspberry Pi. `i686` is x86, for old 32-bit PCs.",
        usage,
        known
            .into_iter()
            .take(PROCESSORS)
            .map(|(_, value)| (value.clone(), value)),
    )
}

fn suggest(bot: &Bot, wish: &Wish) -> Reply {
    let catalog = bot.knowledge.catalog();
    let found = catalog.recommend(wish, SUGGESTED);
    if found.is_empty() {
        return Reply::private(
            "No supported image of the catalog fits. Run `/recommend` again with another use, or `/find`.",
        );
    }
    let mut shown = String::from("**These fit**\n");
    for image in &found {
        let memory = match image.ram_mb {
            Some(needed) => format!("needs {needed} MB of memory"),
            None => "its publisher states no memory requirement".to_owned(),
        };
        let _ = writeln!(
            shown,
            "**{} {}**: {}, {memory}.",
            image.title(),
            image.arch,
            facts(image)
        );
    }
    shown.push_str("\nIn the order of the catalog, supported versions only.");
    let choices = found.iter().map(|image| SelectMenuOption {
        default: false,
        description: None,
        emoji: None,
        label: image.title(),
        value: image.id.clone(),
    });
    Reply::private(shown).choose("image:", "Show an image", choices.collect())
}
