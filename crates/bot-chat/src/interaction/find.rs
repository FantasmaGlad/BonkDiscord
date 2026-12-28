// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_catalog::{Image, Query};
use twilight_model::channel::message::component::SelectMenuOption;

use super::image::facts;
use super::options::Options;
use crate::ask::Ask;
use crate::reply::Reply;
use crate::text;

const PAGE: usize = 8;
const MAX_ID: usize = 100;

pub(super) fn slash(ask: &Ask, options: &Options<'_>) -> Reply {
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
    page(ask, &query, 0)
}

pub(super) fn turn(ask: &Ask, state: &str) -> Reply {
    match read(state) {
        Some((author, ..)) if author != ask.member => ask.refuse("find.other"),
        Some((_, number, query)) => page(ask, &query, number),
        None => ask.refuse("find.expired"),
    }
}

fn read(state: &str) -> Option<(u64, usize, Query)> {
    let (author, rest) = state.split_once(':')?;
    let (number, query) = rest.split_once(':')?;
    Some((
        author.parse().ok()?,
        number.parse().ok()?,
        Query::decode(query)?,
    ))
}

fn page(ask: &Ask, query: &Query, number: usize) -> Reply {
    let catalog = ask.bot.knowledge.catalog();
    if !catalog.is_loaded() {
        return ask.refuse("catalog_missing");
    }
    let found = catalog.select(query);
    if found.is_empty() {
        return ask.refuse("find.none");
    }
    let pages = found.len().div_ceil(PAGE);
    let number = number.min(pages - 1);
    let shown: Vec<&Image> = found
        .iter()
        .skip(number * PAGE)
        .take(PAGE)
        .copied()
        .collect();
    let images = ask.language.count("find.images", found.len());
    let values: [(&str, &dyn std::fmt::Display); 3] = [
        ("images", &images),
        ("page", &(number + 1)),
        ("pages", &pages),
    ];
    let mut list = ask.fill("find.page", &values) + "\n";
    for image in &shown {
        let _ = writeln!(
            list,
            "**{}** {}: {}",
            image.title(),
            image.arch,
            facts(image, ask.language)
        );
    }
    let choices = shown.iter().map(|image| SelectMenuOption {
        default: false,
        description: None,
        emoji: None,
        label: text::cut(&format!("{} {}", image.title(), image.arch), MAX_ID),
        value: image.id.clone(),
    });
    let reply = Reply::public(list).choose("image:", ask.text("image.show"), choices.collect());
    turns(ask, reply, &query.encode(), number, pages)
}

fn turns(ask: &Ask, mut reply: Reply, state: &str, number: usize, pages: usize) -> Reply {
    let mut hidden = false;
    for (label, target) in [
        (ask.text("find.previous"), number.checked_sub(1)),
        (
            ask.text("find.next"),
            Some(number + 1).filter(|next| *next < pages),
        ),
    ] {
        let Some(target) = target else {
            continue;
        };
        let id = format!("find:{}:{target}:{state}", ask.member);
        if id.chars().count() > MAX_ID {
            hidden = true;
        } else {
            reply = reply.action(label, id);
        }
    }
    if hidden {
        reply.text.push('\n');
        reply.text.push_str(ask.text("find.long"));
    }
    reply
}
