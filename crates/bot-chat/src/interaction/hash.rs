// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_catalog::{Sum, Verdict, sums};
use twilight_model::application::interaction::application_command::CommandData;

use super::attachment;
use super::image::NOT_LOADED;
use super::options::Options;
use crate::bot::Bot;
use crate::reply::Reply;
use bot_core::moment;

const MAX_BYTES: u64 = 256 << 10;
const SHOWN: usize = 10;
const EXPECTED: &str =
    "No SHA-256 hash here: 64 hexadecimal digits are expected, or a file such as `SHA256SUMS`.";

pub(super) async fn slash(
    bot: &Bot,
    author: u64,
    data: &CommandData,
    options: &Options<'_>,
) -> Reply {
    let mut text = options.text("sha256").unwrap_or_default().to_owned();
    match attachment::read(bot, author, data, MAX_BYTES).await {
        Ok(Some(file)) => {
            text.push('\n');
            text.push_str(&file);
        }
        Ok(None) => {}
        Err(refusal) => return *refusal,
    }
    check(bot, &text)
}

pub(super) fn message(bot: &Bot, data: &CommandData) -> Reply {
    let mut reply = check(bot, super::targeted(data));
    reply.private = true;
    reply
}

fn check(bot: &Bot, text: &str) -> Reply {
    let catalog = bot.knowledge.catalog();
    if catalog.images().is_empty() {
        return Reply::private(NOT_LOADED);
    }
    let found = sums(text);
    if found.is_empty() {
        return Reply::private(EXPECTED);
    }
    let history = bot.knowledge.history();
    let mut shown = String::new();
    let mut counts = [0_usize; 5];
    let now = moment::now();
    for (at, sum) in found.iter().enumerate() {
        let verdict = catalog.verify(sum, &history, now);
        counts[rank(&verdict)] += 1;
        if at < SHOWN {
            let _ = writeln!(shown, "{}", describe(sum, &verdict));
        }
    }
    if found.len() > SHOWN {
        let _ = writeln!(shown, "Only the first {SHOWN} are listed.");
    }
    if found.len() > 1 {
        let [official, former, different, unknown, expired] = counts;
        let _ = write!(
            shown,
            "\n{} hashes: {official} official, {former} replaced, {different} different, {unknown} unknown",
            found.len()
        );
        if expired > 0 {
            let _ = write!(shown, ", {expired} not confirmed");
        }
        shown.push('.');
    }
    let date = moment::stamp(catalog.sequence());
    let _ = write!(shown, "\nCompared with the signed catalog of {date}");
    if catalog.is_expired(now) {
        let _ = write!(shown, ", expired on {}", moment::stamp(catalog.expires()));
    }
    shown.push('.');
    Reply::public(shown)
}

fn rank(verdict: &Verdict<'_>) -> usize {
    match verdict {
        Verdict::Official(_) => 0,
        Verdict::Former { .. } => 1,
        Verdict::Different(_) => 2,
        Verdict::Unknown => 3,
        Verdict::Expired(_) => 4,
    }
}

fn describe(sum: &Sum, verdict: &Verdict<'_>) -> String {
    let start = &sum.sha256[..12];
    match verdict {
        Verdict::Official(image) => {
            let link = image.download.as_ref().map(|d| d.url.as_str());
            format!(
                "`{start}` OK: **{} {}**, the file of its [publisher](<{}>).",
                image.title(),
                image.arch,
                link.unwrap_or(image.page())
            )
        }
        Verdict::Expired(image) => format!(
            "`{start}` NOT CONFIRMED: **{} {}** in a catalog past its date, which proves nothing.",
            image.title(),
            image.arch
        ),
        Verdict::Former { title, sequence } => format!(
            "`{start}` OLD: **{title}**, replaced in the catalog of {}.",
            moment::day(*sequence)
        ),
        Verdict::Different(image) => format!(
            "`{start}` DIFFERENT: the catalog has another hash for this file name, **{} {}**. The file is damaged, changed, or another build: do not write it.",
            image.title(),
            image.arch
        ),
        Verdict::Unknown => {
            format!(
                "`{start}` UNKNOWN: no image of the catalog has this hash. This says nothing about the file."
            )
        }
    }
}
