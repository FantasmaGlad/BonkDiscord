// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_catalog::Image;
use bot_text::Language;

use super::options::Options;
use crate::ask::Ask;
use crate::digest::channel;
use crate::reply::Reply;
use crate::text;

const LABEL: usize = 14;
const COLUMN: usize = 26;

pub(super) fn image(ask: &Ask, typed: Option<&str>) -> Reply {
    let typed = typed.unwrap_or_default();
    let catalog = ask.bot.knowledge.catalog();
    if !catalog.is_loaded() {
        return ask.refuse("catalog_missing");
    }
    let found = catalog
        .find(typed)
        .or_else(|| catalog.search(typed, 1).into_iter().next());
    match found {
        Some(image) => show(ask, image),
        None => ask.refuse("image.none"),
    }
}

pub(super) fn facts(image: &Image, language: Language) -> String {
    let size = image.download.as_ref();
    let size = size.map(|download| text::size(download.size_bytes, language));
    let released = image.released.as_ref();
    let released = released.map(|day| language.fill("image.released", &[("day", day)]));
    let facts = [size, Some(channel(&image.channel, language)), released];
    facts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

fn show(ask: &Ask, image: &Image) -> Reply {
    let facts = facts(image, ask.language);
    let mut shown = format!("**{} {}**\n{facts}", image.title(), image.arch);
    let mut add = |text: &str| {
        let _ = write!(shown, "\n{text}");
    };
    if !image.usb_boot {
        add(ask.text("image.no_usb"));
    }
    if image.is_stale() {
        add(ask.text("image.stale"));
    }
    if let Some(note) = &image.note {
        add(note);
    }
    let Some(download) = &image.download else {
        add(ask.text("image.page"));
        add(&text::code_block("sh", "bonk write <disk> <file>"));
        return Reply::public(shown).link(ask.text("publisher"), image.page());
    };
    add(&format!("SHA-256 `{}`", download.sha256));
    let command = format!("bonk write <disk> --image {}", image.id);
    add(&text::code_block("sh", &command));
    Reply::public(shown)
        .link(ask.text("download_link"), &download.url)
        .link(ask.text("publisher"), image.page())
}

pub(super) fn compare(ask: &Ask, options: &Options<'_>) -> Reply {
    let catalog = ask.bot.knowledge.catalog();
    if !catalog.is_loaded() {
        return ask.refuse("catalog_missing");
    }
    let read = |name: &str| {
        let typed = options.text(name).unwrap_or_default();
        catalog
            .find(typed)
            .or_else(|| catalog.search(typed, 1).into_iter().next())
    };
    let (Some(first), Some(second)) = (read("first"), read("second")) else {
        return ask.refuse("compare.two");
    };
    if first.id == second.id {
        return ask.refuse("compare.same");
    }
    let mut table = String::new();
    let pairs = rows(ask, first).into_iter().zip(rows(ask, second));
    for ((label, left), (_, right)) in pairs {
        let label = text::cell(label, LABEL);
        let _ = writeln!(table, "{label}{} {right}", text::cell(&left, COLUMN));
    }
    let title = ask.fill(
        "compare.title",
        &[("first", &first.title()), ("second", &second.title())],
    );
    Reply::public(format!("{title}\n{}", text::code_block("text", &table)))
}

fn rows(ask: &Ask, image: &Image) -> [(&'static str, String); 10] {
    let or_not =
        |value: Option<String>| value.unwrap_or_else(|| ask.text("compare.missing").to_owned());
    let size = image.download.as_ref();
    let size = size.map(|download| text::size(download.size_bytes, ask.language));
    let memory = image
        .ram_mb
        .map(|megabytes| text::size(megabytes * 1_000_000, ask.language));
    let usb = if image.usb_boot {
        "compare.yes"
    } else {
        "compare.no"
    };
    [
        ("compare.version", image.version.clone()),
        ("compare.edition", or_not(image.edition.clone())),
        ("compare.arch", image.arch.clone()),
        ("compare.kind", or_not(image.kind.clone())),
        ("compare.desktop", or_not(image.desktop.clone())),
        ("compare.size", or_not(size)),
        ("compare.memory", or_not(memory)),
        ("compare.released", or_not(image.released.clone())),
        ("compare.support", channel(&image.channel, ask.language)),
        ("compare.usb", ask.text(usb).to_owned()),
    ]
    .map(|(key, value)| (ask.text(key), value))
}
