// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_catalog::{Image, Query};
use twilight_model::channel::message::component::SelectMenuOption;

use super::image::{NOT_LOADED, facts};
use super::options::Options;
use crate::bot::Bot;
use crate::reply::Reply;
use crate::text;

const PAGE: usize = 8;
const MAX_ID: usize = 100;

pub(super) fn slash(bot: &Bot, options: &Options<'_>) -> Reply {
    let text = |name: &str| options.text(name).map(str::to_owned);
    let query = Query {
        system: text("system"),
        arch: text("arch"),
        kind: text("type"),
        desktop: text("desktop"),
        usage: text("use"),
        max_gb: options.number("max_gb"),
        text: text("text").unwrap_or_default(),
    };
    page(bot, &query, 0)
}

pub(super) fn turn(bot: &Bot, state: &str) -> Reply {
    let read = state
        .split_once(':')
        .and_then(|(number, query)| Some((number.parse::<usize>().ok()?, Query::decode(query)?)));
    match read {
        Some((number, query)) => page(bot, &query, number),
        None => Reply::private("This search has expired. Run `/find` again."),
    }
}

fn page(bot: &Bot, query: &Query, number: usize) -> Reply {
    let catalog = bot.knowledge.catalog();
    if catalog.images().is_empty() {
        return Reply::private(NOT_LOADED);
    }
    let found = catalog.select(query);
    if found.is_empty() {
        return Reply::private("No image of the catalog matches every filter. Remove one.");
    }
    let pages = found.len().div_ceil(PAGE);
    let number = number.min(pages - 1);
    let shown: Vec<&Image> = found
        .iter()
        .skip(number * PAGE)
        .take(PAGE)
        .copied()
        .collect();
    let mut list = format!(
        "**{}**, page {} of {pages}\n",
        text::count(found.len(), "image", "images"),
        number + 1
    );
    for image in &shown {
        let _ = writeln!(
            list,
            "**{}** {}: {}",
            image.title(),
            image.arch,
            facts(image)
        );
    }
    let choices = shown.iter().map(|image| SelectMenuOption {
        default: false,
        description: None,
        emoji: None,
        label: text::cut(&format!("{} {}", image.title(), image.arch), MAX_ID),
        value: image.id.clone(),
    });
    let reply = Reply::public(list).choose("image:", "Show an image", choices.collect());
    turns(reply, &query.encode(), number, pages)
}

fn turns(mut reply: Reply, state: &str, number: usize, pages: usize) -> Reply {
    let mut hidden = false;
    for (label, target) in [
        ("Previous", number.checked_sub(1)),
        ("Next", Some(number + 1).filter(|next| *next < pages)),
    ] {
        let Some(target) = target else {
            continue;
        };
        let id = format!("find:{target}:{state}");
        if id.chars().count() > MAX_ID {
            hidden = true;
        } else {
            reply = reply.action(label, id);
        }
    }
    if hidden {
        reply.text.push_str(
            "\nThis search is too long for page buttons. Shorten the text to see the rest.",
        );
    }
    reply
}
