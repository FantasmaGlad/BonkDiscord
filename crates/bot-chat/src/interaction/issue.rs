// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::time::Instant;

use bot_github::{ClientError, Kind, Topic};

use super::options::Options;
use crate::ask::Ask;
use crate::reply::Reply;
use crate::text;

pub(super) async fn issue(ask: &Ask, options: &Options<'_>) -> Reply {
    let bot = &ask.bot;
    let repository = options.text("repository").unwrap_or(&bot.settings.product);
    let mut known = bot.settings.repositories.iter();
    if !known.any(|known| known == repository) {
        return ask.refuse("issue.repository");
    }
    let Some(number) = options.number("number") else {
        return ask.refuse("issue.number");
    };
    if let Some(refusal) = ask.refusal() {
        return refusal;
    }
    if bot.lookups.admit(0, Instant::now()).is_err() {
        return ask.refuse("issue.often");
    }
    match bot.github.topic(repository, number).await {
        Ok(topic) => {
            Reply::public(describe_topic(ask, &topic)).link(ask.text("issue.link"), &topic.url)
        }
        Err(ClientError::NotFound) => {
            let values: [(&str, &dyn std::fmt::Display); 2] =
                [("repository", &repository), ("number", &number)];
            Reply::private(ask.fill("issue.none", &values))
        }
        Err(error) => {
            tracing::warn!(%error, "GitHub is not reached");
            ask.refuse("issue.silent")
        }
    }
}

fn describe_topic(ask: &Ask, topic: &Topic) -> String {
    let kind = match topic.kind {
        Kind::Issue => "issue.issue",
        Kind::PullRequest => "issue.pull",
    };
    let state = if topic.open {
        "issue.open"
    } else {
        "issue.closed"
    };
    let labels = if topic.labels.is_empty() {
        String::new()
    } else {
        format!(", {}", text::plain(&topic.labels.join(", ")))
    };
    let author = text::plain(&topic.author);
    format!(
        "**{} #{}: {}**\n{}, {}{labels}, {}.\n{}",
        topic.key.repository,
        topic.key.number,
        text::plain(&topic.title),
        ask.text(kind),
        ask.text(state),
        ask.fill("issue.by", &[("author", &author)]),
        text::foreign(&topic.body, 900)
    )
}
