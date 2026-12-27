// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_catalog::{Field, Wish};
use twilight_model::channel::message::component::SelectMenuOption;

use super::complete::label;
use super::image::facts;
use crate::ask::Ask;
use crate::reply::Reply;
use crate::text;

const SUGGESTED: usize = 3;
const PROCESSORS: usize = 5;
const MEMORY: [u64; 3] = [2, 4, 8];
const MUCH: u64 = 16;

pub(super) fn start(ask: &Ask) -> Reply {
    let uses = ask.bot.knowledge.catalog().values(Field::Usage, "");
    if uses.is_empty() {
        return ask.refuse("catalog_missing");
    }
    let choices = uses.into_iter().map(|usage| SelectMenuOption {
        default: false,
        description: None,
        emoji: None,
        label: label(ask, &usage),
        value: usage.id,
    });
    let question = format!("**{}**", ask.text("recommend.use"));
    let hint = ask.text("recommend.use_hint");
    Reply::private(question).choose("pick:", hint, choices.collect())
}

pub(super) fn next(ask: &Ask, state: &str, chosen: Option<&str>) -> Reply {
    let answers: Vec<&str> = match chosen {
        Some(usage) => vec![usage],
        None => state.split('|').collect(),
    };
    match answers[..] {
        [usage] => processor(ask, usage),
        [_, _] => memory(ask, state),
        [_, _, _] => {
            let answers = [("recommend.yes", "y"), ("recommend.no", "n")];
            let answers = answers.map(|(key, value)| (ask.text(key).to_owned(), value.to_owned()));
            question(ask.text("recommend.first"), state, answers)
        }
        [usage, arch, memory, first] => suggest(
            ask,
            &Wish {
                usage: usage.to_owned(),
                arch: arch.to_owned(),
                memory_gb: memory.parse().ok().filter(|gb| *gb > 0),
                first_time: first == "y",
            },
        ),
        _ => ask.refuse("recommend.expired"),
    }
}

fn question(text: &str, state: &str, answers: impl IntoIterator<Item = (String, String)>) -> Reply {
    let question = Reply::private(text);
    answers.into_iter().fold(question, |reply, (label, value)| {
        reply.action(&label, format!("pick:{state}|{value}"))
    })
}

fn memory(ask: &Ask, state: &str) -> Reply {
    let sizes = MEMORY.map(|gb| {
        let label = text::size(gb * 1_000_000_000, ask.language);
        (label.replace(".0", "").replace(",0", ""), gb.to_string())
    });
    let more = (ask.text("recommend.more").to_owned(), MUCH.to_string());
    let unknown = (ask.text("recommend.unknown").to_owned(), "0".to_owned());
    question(
        ask.text("recommend.memory"),
        state,
        sizes.into_iter().chain([more, unknown]),
    )
}

fn processor(ask: &Ask, usage: &str) -> Reply {
    let known = ask.bot.knowledge.catalog().values(Field::Arch, "");
    let known = known.into_iter().take(PROCESSORS);
    question(
        ask.text("recommend.cpu"),
        usage,
        known.map(|arch| (arch.id.clone(), arch.id)),
    )
}

fn suggest(ask: &Ask, wish: &Wish) -> Reply {
    let catalog = ask.bot.knowledge.catalog();
    let found = catalog.recommend(wish, SUGGESTED);
    if found.is_empty() {
        return ask.refuse("recommend.none");
    }
    let mut shown = format!("**{}**\n", ask.text("recommend.title"));
    for image in &found {
        let memory = match image.ram_mb {
            Some(needed) => ask.fill("recommend.needs", &[("memory", &needed)]),
            None => ask.text("recommend.unstated").to_owned(),
        };
        let _ = writeln!(
            shown,
            "**{} {}**: {}, {memory}.",
            image.title(),
            image.arch,
            facts(image, ask.language)
        );
    }
    let _ = write!(shown, "\n{}", ask.text("recommend.order"));
    let choices = found.iter().map(|image| SelectMenuOption {
        default: false,
        description: None,
        emoji: None,
        label: image.title(),
        value: image.id.clone(),
    });
    Reply::private(shown).choose("image:", ask.text("image.show"), choices.collect())
}
