// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Display;
use std::fmt::Write as _;

use bot_catalog::{Image, Sum, Verdict, sums};
use bot_core::moment;
use twilight_model::application::interaction::application_command::CommandData;

use super::attachment;
use super::options::Options;
use crate::ask::Ask;
use crate::reply::Reply;

const MAX_BYTES: u64 = 256 << 10;
const SHOWN: usize = 10;

pub(super) async fn slash(ask: &Ask, data: &CommandData, options: &Options<'_>) -> Reply {
    let mut text = options.text("sha256").unwrap_or_default().to_owned();
    match attachment::read(ask, data, MAX_BYTES).await {
        Ok(Some(file)) => {
            text.push('\n');
            text.push_str(&file);
        }
        Ok(None) => {}
        Err(refusal) => return *refusal,
    }
    check(ask, &text)
}

pub(super) fn message(ask: &Ask, data: &CommandData) -> Reply {
    let mut reply = check(ask, super::targeted(data));
    reply.private = true;
    reply
}

fn check(ask: &Ask, text: &str) -> Reply {
    let catalog = ask.bot.knowledge.catalog();
    if catalog.images().is_empty() {
        return ask.refuse("catalog_missing");
    }
    let found = sums(text);
    if found.is_empty() {
        return ask.refuse("hash.expected");
    }
    let history = ask.bot.knowledge.history();
    let mut shown = String::new();
    let mut counts = [0_usize; 5];
    let now = moment::now();
    for (at, sum) in found.iter().enumerate() {
        let verdict = catalog.verify(sum, &history, now);
        counts[rank(&verdict)] += 1;
        if at < SHOWN {
            let _ = writeln!(shown, "{}", describe(ask, sum, &verdict));
        }
    }
    if found.len() > SHOWN {
        let _ = writeln!(shown, "{}", ask.fill("hash.first", &[("n", &SHOWN)]));
    }
    if found.len() > 1 {
        let [official, former, different, unknown, expired] = counts;
        let values: [(&str, &dyn Display); 6] = [
            ("n", &found.len()),
            ("official", &official),
            ("former", &former),
            ("different", &different),
            ("unknown", &unknown),
            ("expired", &expired),
        ];
        let _ = write!(shown, "\n{}", ask.fill("hash.total", &values));
    }
    let date = moment::stamp(catalog.sequence());
    let end = moment::stamp(catalog.expires());
    let key = if catalog.is_expired(now) {
        "hash.date_expired"
    } else {
        "hash.date"
    };
    let _ = write!(
        shown,
        "\n{}",
        ask.fill(key, &[("date", &date), ("end", &end)])
    );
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

fn describe(ask: &Ask, sum: &Sum, verdict: &Verdict<'_>) -> String {
    let start = &sum.sha256[..12];
    let named = |image: &Image| format!("{} {}", image.title(), image.arch);
    match verdict {
        Verdict::Official(image) => {
            let link = image.download.as_ref().map(|d| d.url.as_str());
            let link = link.unwrap_or(image.page());
            let values: [(&str, &dyn Display); 3] =
                [("start", &start), ("title", &named(image)), ("link", &link)];
            ask.fill("hash.official", &values)
        }
        Verdict::Expired(image) => ask.fill(
            "hash.expired",
            &[("start", &start), ("title", &named(image))],
        ),
        Verdict::Former { title, sequence } => {
            let day = moment::day(*sequence);
            let values: [(&str, &dyn Display); 3] =
                [("start", &start), ("title", title), ("day", &day)];
            ask.fill("hash.former", &values)
        }
        Verdict::Different(image) => ask.fill(
            "hash.different",
            &[("start", &start), ("title", &named(image))],
        ),
        Verdict::Unknown => ask.fill("hash.unknown", &[("start", &start)]),
    }
}
