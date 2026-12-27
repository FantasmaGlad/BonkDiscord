// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;
use std::time::Instant;

use bot_github::{ClientError, Kind, Topic};
use bot_knowledge::ErrorCode;
use twilight_model::application::interaction::Interaction;
use twilight_model::application::interaction::application_command::CommandData;

use super::options::Options;
use crate::announce;
use crate::bot::Bot;
use crate::reply::Reply;
use crate::text;

const MAX_CODES: usize = 5;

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
        None => Reply::private("No Bonk error code matches. `/explain` completes as you type."),
    }
}

pub(super) fn explain_message(bot: &Bot, data: &CommandData) -> Reply {
    let found = bot.knowledge.codes.named_in(super::targeted(data));
    if found.is_empty() {
        return Reply::private("This message contains no Bonk error code.");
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

pub(super) async fn issue(bot: &Bot, author: u64, options: &Options<'_>) -> Reply {
    let repository = options.text("repository").unwrap_or(&bot.settings.product);
    if !bot
        .settings
        .repositories
        .iter()
        .any(|known| known == repository)
    {
        return Reply::private("Choose a repository from the list.");
    }
    let Some(number) = options.number("number") else {
        return Reply::private("Give the number of the issue or pull request.");
    };
    if let Some(refusal) = bot.refusal(author) {
        return refusal;
    }
    if bot.lookups.admit(0, Instant::now()).is_err() {
        return Reply::private("Too many GitHub lookups. Try again in a few minutes.");
    }
    match bot.github.topic(repository, number).await {
        Ok(topic) => Reply::public(describe_topic(&topic)).link("Open on GitHub", &topic.url),
        Err(ClientError::NotFound) => Reply::private(format!(
            "{repository} has no issue or pull request #{number}."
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
        format!(", {}", text::plain(&topic.labels.join(", ")))
    };
    format!(
        "**{} #{}: {}**\n{kind}, {state}{labels}, by {}.\n{}",
        topic.key.repository,
        topic.key.number,
        text::plain(&topic.title),
        text::plain(&topic.author),
        text::foreign(&topic.body, 900)
    )
}

pub(super) fn help(bot: &Bot) -> Reply {
    let mut shown = String::from("**Bonk on Discord**\n");
    for command in crate::listing(
        bot.simulator.machines(),
        &bot.knowledge.setup,
        &bot.settings,
    ) {
        let _ = writeln!(shown, "`/{}` {}.", command.name, command.summary);
    }
    let _ = write!(
        shown,
        "\nA mention also runs a command; the machine is optional:\n{}\nOn a message, the menu Apps runs its commands, explains its error codes or checks its hashes.",
        text::code_block("text", "@Bonk list --all\n@Bonk windows-laptop list --all")
    );
    Reply::private(shown).link("Reference", &format!("{}/cli", bot.settings.site))
}

pub(super) fn invite(bot: &Bot) -> Reply {
    if bot.settings.invite.is_none() {
        return Reply::private("No invitation is configured.");
    }
    let page = format!("{}/join", bot.settings.site);
    Reply::public(format!("**The Bonk server**\n{page}")).link("Join", &page)
}

pub(super) fn add(bot: &Bot) -> Reply {
    match bot.settings.install_link() {
        Some(link) => {
            Reply::public("**Add Bonk to your server**\nAdding the bot requires the Manage Server permission there.")
                .link("Add the bot", &link)
        }
        None => Reply::private(
            "This bot serves the Bonk server only.",
        ),
    }
}

pub(super) fn bonk(interaction: &Interaction, options: &Options<'_>) -> Reply {
    match (interaction.author_id(), options.member("member")) {
        (Some(author), Some(target)) if author == target => {
            Reply::public(format!("<@{author}> bonks themself. Verification: passed."))
        }
        (Some(author), Some(target)) => Reply::public(format!(
            "<@{author}> bonks <@{target}>. Verification: passed."
        )),
        _ => Reply::private("Choose a member."),
    }
}
