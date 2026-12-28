// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Display;
use std::fmt::Write as _;

use bot_catalog::{Catalog, Image, Sum, Verdict, sums};
use bot_core::moment;
use twilight_model::application::interaction::application_command::CommandData;

use super::attachment;
use super::options::Options;
use crate::ask::Ask;
use crate::reply::{LIMIT, Reply};

const MAX_BYTES: u64 = 256 << 10;

type Judged<'a> = (&'a Sum, Verdict<'a>);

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
    if !catalog.is_loaded() {
        return ask.refuse("catalog_missing");
    }
    let found = sums(text);
    if found.is_empty() {
        return ask.refuse("hash.expected");
    }
    let history = ask.bot.knowledge.history();
    let now = moment::now();
    let verdicts = found.iter();
    let verdicts = verdicts.map(|sum| (sum, catalog.verify(sum, &history, now)));
    let mut verdicts: Vec<_> = verdicts.collect();
    verdicts.sort_by_key(|(_, verdict)| rank(verdict));
    Reply::public(list(
        ask,
        &verdicts,
        &summary(ask, &catalog, &verdicts, now),
    ))
}

fn list(ask: &Ask, verdicts: &[Judged<'_>], summary: &str) -> String {
    let end = |left: usize| match left {
        0 => summary.to_owned(),
        _ => format!("{}\n{summary}", ask.language.count("hash.hidden", left)),
    };
    let (mut shown, mut left) = (String::new(), verdicts.len());
    for (sum, verdict) in verdicts {
        let longer = format!("{shown}{}\n", describe(ask, sum, verdict));
        if longer.chars().count() + end(left - 1).chars().count() > LIMIT {
            break;
        }
        (shown, left) = (longer, left - 1);
    }
    shown + &end(left)
}

fn summary(ask: &Ask, catalog: &Catalog, verdicts: &[Judged<'_>], now: u64) -> String {
    let mut shown = String::new();
    if verdicts.len() > 1 {
        let mut counts = [0_usize; 5];
        for (_, verdict) in verdicts {
            counts[rank(verdict)] += 1;
        }
        let [different, former, expired, unknown, official] = counts;
        let values: [(&str, &dyn Display); 6] = [
            ("n", &verdicts.len()),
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
    let date = ask.fill(key, &[("date", &date), ("end", &end)]);
    let _ = write!(shown, "\n{date}");
    shown
}

fn rank(verdict: &Verdict<'_>) -> usize {
    match verdict {
        Verdict::Different(_) => 0,
        Verdict::Former { .. } => 1,
        Verdict::Expired(_) => 2,
        Verdict::Unknown => 3,
        Verdict::Official(_) => 4,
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
