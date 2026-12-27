// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_catalog::Image;

use super::options::Options;
use crate::bot::Bot;
use crate::reply::Reply;
use crate::text;

pub(super) const NOT_LOADED: &str = "The catalog is not loaded. Try again in a minute.";
const LABEL: usize = 14;
const COLUMN: usize = 26;

pub(super) fn image(bot: &Bot, typed: Option<&str>) -> Reply {
    let typed = typed.unwrap_or_default();
    let catalog = bot.knowledge.catalog();
    if catalog.images().is_empty() {
        return Reply::private(NOT_LOADED);
    }
    let found = catalog
        .find(typed)
        .or_else(|| catalog.search(typed, 1).into_iter().next());
    match found {
        Some(image) => show(image),
        None => Reply::private("No image of the catalog matches. `/image` completes as you type."),
    }
}

pub(super) fn facts(image: &Image) -> String {
    let mut facts: Vec<String> = Vec::new();
    facts.extend(image.download.as_ref().map(|d| text::size(d.size_bytes)));
    facts.push(image.channel.replace('_', " "));
    facts.extend(image.released.as_ref().map(|day| format!("released {day}")));
    facts.join(", ")
}

fn show(image: &Image) -> Reply {
    let mut shown = format!("**{} {}**\n{}", image.title(), image.arch, facts(image));
    if !image.usb_boot {
        shown.push_str("\nDoes not boot from a USB drive.");
    }
    if image.is_stale() {
        shown.push_str(
            "\nThe publisher did not answer at the last check: this is the last verified link.",
        );
    }
    if let Some(note) = &image.note {
        let _ = write!(shown, "\n{note}");
    }
    let Some(download) = &image.download else {
        let command = text::code_block("sh", "bonk write <disk> <file>");
        let _ = write!(
            shown,
            "\nThis image is downloaded from the page of its publisher.\n{command}"
        );
        return Reply::public(shown).link("Publisher", image.page());
    };
    let command = format!("bonk write <disk> --image {}", image.id);
    let _ = write!(
        shown,
        "\nSHA-256 `{}`\n{}",
        download.sha256,
        text::code_block("sh", &command)
    );
    Reply::public(shown)
        .link("Download", &download.url)
        .link("Publisher", image.page())
}

pub(super) fn compare(bot: &Bot, options: &Options<'_>) -> Reply {
    let catalog = bot.knowledge.catalog();
    if catalog.images().is_empty() {
        return Reply::private(NOT_LOADED);
    }
    let read = |name: &str| {
        let typed = options.text(name).unwrap_or_default();
        catalog
            .find(typed)
            .or_else(|| catalog.search(typed, 1).into_iter().next())
    };
    let (Some(first), Some(second)) = (read("first"), read("second")) else {
        return Reply::private(
            "Two images of the catalog are expected. `/compare` completes as you type.",
        );
    };
    if first.id == second.id {
        return Reply::private("Both names lead to the same image.");
    }
    let mut table = String::new();
    for ((label, left), (_, right)) in rows(first).into_iter().zip(rows(second)) {
        let cell = |value: &str| text::cell(value, COLUMN);
        let _ = writeln!(table, "{label:<LABEL$}{} {}", cell(&left), right);
    }
    Reply::public(format!(
        "**{}** and **{}**\n{}",
        first.title(),
        second.title(),
        text::code_block("text", &table)
    ))
}

fn rows(image: &Image) -> [(&'static str, String); 10] {
    let or_not = |value: &Option<String>| value.clone().unwrap_or_else(|| "not given".to_owned());
    let size = image.download.as_ref();
    let memory = image.ram_mb.map(|megabytes| format!("{megabytes} MB"));
    let answer = |yes: bool| if yes { "yes" } else { "no" }.to_owned();
    [
        ("Version", image.version.clone()),
        ("Edition", or_not(&image.edition)),
        ("Architecture", image.arch.clone()),
        ("Type", or_not(&image.kind)),
        ("Desktop", or_not(&image.desktop)),
        ("Size", or_not(&size.map(|d| text::size(d.size_bytes)))),
        ("Memory", or_not(&memory)),
        ("Released", or_not(&image.released)),
        ("Support", image.channel.replace('_', " ")),
        ("USB boot", answer(image.usb_boot)),
    ]
}
