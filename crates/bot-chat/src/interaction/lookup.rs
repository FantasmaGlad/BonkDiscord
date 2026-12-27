// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;
use std::time::Instant;

use bot_github::{ClientError, Kind, Topic};
use bot_knowledge::ErrorCode;
use twilight_model::application::interaction::Interaction;
use twilight_model::application::interaction::application_command::CommandData;
use twilight_model::guild::Permissions;

use super::options::Options;
use crate::announce;
use crate::bot::Bot;
use crate::reply::Reply;
use crate::text;

const MAX_CODES: usize = 5;
const NEEDED: u64 = Permissions::VIEW_CHANNEL
    .union(Permissions::SEND_MESSAGES)
    .union(Permissions::EMBED_LINKS)
    .union(Permissions::ATTACH_FILES)
    .bits();

pub(super) fn machines(bot: &Bot) -> Reply {
    let mut shown = String::from("**Simulated machines**\n");
    for machine in bot.simulator.machines().all() {
        let _ = writeln!(
            shown,
            "`{}` {}: {}.",
            machine.id, machine.title, machine.summary
        );
    }
    let files: Vec<String> = bot
        .simulator
        .sandbox()
        .sample_names()
        .map(|name| format!("`{name}`"))
        .collect();
    let _ = write!(
        shown,
        "\n**Files on each machine**\n{}\n\nThe disks are listed by `/run` with `bonk list --all`.",
        files.join(", ")
    );
    Reply::public(shown)
}

fn describe(code: &ErrorCode) -> String {
    let causes: String = code
        .causes
        .iter()
        .map(|cause| format!("> {cause}\n"))
        .collect();
    format!(
        "**{} {}**\nExit code {}.\n{causes}{}",
        code.code, code.title, code.exit_code, code.remedy
    )
}

pub(super) fn explain(bot: &Bot, typed: Option<&str>) -> Reply {
    let typed = typed.unwrap_or_default();
    let codes = &bot.knowledge.codes;
    match codes.find(typed).or_else(|| codes.search(typed).next()) {
        Some(code) => Reply::public(describe(code)),
        None => Reply::private("No error code of Bonk matches. `/explain` completes as you type."),
    }
}

pub(super) fn explain_message(bot: &Bot, data: &CommandData) -> Reply {
    let found = bot.knowledge.codes.named_in(super::targeted(data));
    if found.is_empty() {
        return Reply::private("This message names no error code of Bonk.");
    }
    let shown: Vec<String> = found.into_iter().take(MAX_CODES).map(describe).collect();
    Reply::private(shown.join("\n\n"))
}

pub(super) fn release(bot: &Bot) -> Reply {
    match bot.knowledge.release() {
        Some(release) => {
            Reply::public(announce::describe(&release)).link("Release", &release.html_url)
        }
        None => Reply::private("The latest release is not loaded. Try again in a minute."),
    }
}

pub(super) fn install(bot: &Bot, system: Option<&str>) -> Reply {
    let install = &bot.knowledge.install;
    match install.find(system.unwrap_or_default()) {
        Some(guide) => Reply::public(format!(
            "**Bonk on {}**\n{}\n{}",
            guide.title,
            text::code_block(&guide.shell, &guide.command),
            guide.note
        ))
        .link("Install page", &install.page),
        None => Reply::private(format!("Every system is on {}.", install.page)),
    }
}

pub(super) async fn issue(bot: &Bot, author: u64, options: &Options<'_>) -> Reply {
    let repository = options.text("repository").unwrap_or(&bot.settings.product);
    if !bot
        .settings
        .repositories
        .iter()
        .any(|known| known == repository)
    {
        return Reply::private("This repository is not followed.");
    }
    let Some(number) = options.number("number") else {
        return Reply::private("A number is expected.");
    };
    if let Some(refusal) = bot.refusal(author) {
        return refusal;
    }
    if bot.lookups.admit(0, Instant::now()).is_err() {
        return Reply::private("GitHub is read too often. Try again in a few minutes.");
    }
    match bot.github.topic(repository, number).await {
        Ok(topic) => Reply::public(describe_topic(&topic)).link("Open on GitHub", &topic.url),
        Err(ClientError::NotFound) => Reply::private(format!(
            "{repository} has no issue or pull request {number}."
        )),
        Err(error) => {
            tracing::warn!(%error, "GitHub is not reached");
            Reply::private("GitHub does not answer. Try again in a minute.")
        }
    }
}

fn describe_topic(topic: &Topic) -> String {
    let kind = match topic.kind {
        Kind::Issue => "Issue",
        Kind::PullRequest => "Pull request",
    };
    let state = if topic.open { "open" } else { "closed" };
    let labels = if topic.labels.is_empty() {
        String::new()
    } else {
        format!(", {}", topic.labels.join(", "))
    };
    format!(
        "**{} {}: {}**\n{kind}, {state}{labels}, by {}.\n{}",
        topic.key.repository,
        topic.key.number,
        topic.title,
        topic.author,
        text::cut(&topic.body, 900)
    )
}

pub(super) fn help(bot: &Bot) -> Reply {
    let mut shown = String::from("**Bonk on Discord**\n");
    for command in crate::listing(bot.simulator.machines(), &bot.knowledge.install) {
        let _ = writeln!(shown, "`/{}` {}.", command.name, command.summary);
    }
    let _ = write!(
        shown,
        "\nA mention runs a command too, with a machine first or not:\n{}\nOn a message, the menu Apps runs its commands or explains its error codes.",
        text::code_block("text", "@Bonk list --all\n@Bonk windows-laptop list --all")
    );
    Reply::private(shown).link("Reference", &format!("{}/cli", bot.settings.site))
}

pub(super) fn server(bot: &Bot) -> Reply {
    if bot.settings.invite.is_none() {
        return Reply::private("The server is not open yet.");
    }
    let page = format!("{}/join", bot.settings.site);
    Reply::public(format!("**The Bonk server**\n{page}")).link("Join", &page)
}

pub(super) fn invite(bot: &Bot) -> Reply {
    if !bot.settings.installable {
        return Reply::private(
            "This bot answers on the Bonk server only for now. `/server` gives its invitation.",
        );
    }
    let application = bot.settings.application;
    let page = format!(
        "https://discord.com/oauth2/authorize?client_id={application}&permissions={NEEDED}&scope=bot+applications.commands"
    );
    Reply::public("**Add Bonk to your server**\nThe right to manage that server is needed.")
        .link("Add the bot", &page)
}

pub(super) fn bonk(interaction: &Interaction, options: &Options<'_>) -> Reply {
    match (interaction.author_id(), options.member("member")) {
        (Some(author), Some(target)) if author == target => {
            Reply::public(format!("<@{author}> bonks themself. Verification: passed."))
        }
        (Some(author), Some(target)) => Reply::public(format!(
            "<@{author}> bonks <@{target}>. Verification: passed."
        )),
        _ => Reply::private("A member is expected."),
    }
}
