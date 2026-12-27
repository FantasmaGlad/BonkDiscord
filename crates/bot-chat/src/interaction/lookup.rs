// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;
use std::time::Instant;

use bot_github::{ClientError, Kind, Topic};
use bot_knowledge::ErrorCode;
use twilight_model::application::interaction::application_command::CommandData;

use super::options::Options;
use crate::announce;
use crate::ask::Ask;
use crate::reply::Reply;
use crate::text;

const MAX_CODES: usize = 5;

pub(super) fn machines(ask: &Ask) -> Reply {
    let simulator = &ask.bot.simulator;
    let mut shown = format!("**{}**\n", ask.text("machines.title"));
    for machine in simulator.machines().all() {
        let title = ask.language.data("machine", &machine.id, &machine.title);
        let summary = ask.language.data("disks", &machine.id, &machine.summary);
        let _ = writeln!(shown, "`{}` {title}: {summary}.", machine.id);
    }
    let files: Vec<String> = simulator
        .sandbox()
        .sample_names()
        .map(|name| format!("`{name}`"))
        .collect();
    let _ = write!(
        shown,
        "\n**{}**\n{}\n\n{}",
        ask.text("machines.files"),
        files.join(", "),
        ask.text("machines.disks")
    );
    Reply::public(shown)
}

fn describe(ask: &Ask, code: &ErrorCode) -> String {
    let causes: String = code
        .causes
        .iter()
        .map(|cause| format!("> {cause}\n"))
        .collect();
    let exit = ask.fill("explain.exit", &[("code", &code.exit_code)]);
    format!(
        "**{} {}**\n{exit}\n{causes}{}",
        code.code, code.title, code.remedy
    )
}

pub(super) fn explain(ask: &Ask, typed: Option<&str>) -> Reply {
    let typed = typed.unwrap_or_default();
    let codes = &ask.bot.knowledge.codes;
    match codes.find(typed).or_else(|| codes.search(typed).next()) {
        Some(code) => Reply::public(describe(ask, code)),
        None => ask.refuse("explain.none"),
    }
}

pub(super) fn explain_message(ask: &Ask, data: &CommandData) -> Reply {
    let found = ask.bot.knowledge.codes.named_in(super::targeted(data));
    if found.is_empty() {
        return ask.refuse("explain.message");
    }
    let found = found.into_iter().take(MAX_CODES);
    let shown: Vec<String> = found.map(|code| describe(ask, code)).collect();
    Reply::private(shown.join("\n\n"))
}

pub(super) fn release(ask: &Ask) -> Reply {
    match ask.bot.knowledge.release() {
        Some(release) => Reply::public(announce::describe(&release))
            .link(ask.text("release.link"), &release.html_url),
        None => ask.refuse("release.missing"),
    }
}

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

pub(super) fn help(ask: &Ask) -> Reply {
    let bot = &ask.bot;
    let mut shown = format!("**{}**\n", ask.text("help.title"));
    let machines = bot.simulator.machines();
    for command in crate::listing(machines, &bot.knowledge.setup, &bot.settings) {
        let summary = ask.text(&format!("command.{}", command.name));
        let _ = writeln!(shown, "`/{}` {summary}.", command.name);
    }
    let examples = "@Bonk list --all\n@Bonk windows-laptop list --all";
    let _ = write!(
        shown,
        "\n{}\n{}\n{}",
        ask.text("help.mention"),
        text::code_block("text", examples),
        ask.text("help.menu")
    );
    let page = format!("{}/cli", bot.settings.site);
    Reply::private(shown).link(ask.text("help.link"), &page)
}

pub(super) fn invite(ask: &Ask) -> Reply {
    let settings = &ask.bot.settings;
    if settings.invite.is_none() {
        return ask.refuse("invite.none");
    }
    let page = format!("{}/join", settings.site);
    let title = ask.text("invite.title");
    Reply::public(format!("**{title}**\n{page}")).link(ask.text("invite.link"), &page)
}

pub(super) fn add(ask: &Ask) -> Reply {
    match ask.bot.settings.install_link() {
        Some(link) => Reply::public(ask.text("add.text")).link(ask.text("add.link"), &link),
        None => ask.refuse("add.none"),
    }
}

pub(super) fn bonk(ask: &Ask, options: &Options<'_>) -> Reply {
    let Some(target) = options.member("member") else {
        return ask.refuse("bonk.none");
    };
    let key = if target.get() == ask.member {
        "bonk.self"
    } else {
        "bonk.other"
    };
    Reply::public(ask.fill(key, &[("author", &ask.member), ("target", &target)]))
}
