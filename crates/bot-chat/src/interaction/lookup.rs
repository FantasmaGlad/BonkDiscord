// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;
use std::time::Instant;

use bot_github::{ClientError, Kind, Topic};
use bot_knowledge::{ErrorCode, Image};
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
        None => Reply::private("No error code of Bonk matches. `/explain` completes as you type."),
    }
}

pub(super) fn explain_message(bot: &Bot, data: &CommandData) -> Reply {
    let content = data
        .resolved
        .as_ref()
        .and_then(|resolved| resolved.messages.values().next())
        .map(|message| message.content.as_str())
        .unwrap_or_default();
    let found = bot.knowledge.codes.named_in(content);
    if found.is_empty() {
        return Reply::private("This message names no error code of Bonk.");
    }
    let shown: Vec<String> = found.into_iter().take(MAX_CODES).map(describe).collect();
    Reply::private(shown.join("\n\n"))
}

pub(super) fn image(bot: &Bot, typed: Option<&str>) -> Reply {
    let typed = typed.unwrap_or_default();
    let catalog = bot.knowledge.catalog();
    if catalog.is_empty() {
        return Reply::private("The catalog is not loaded. Try again in a minute.");
    }
    let found = catalog
        .find(typed)
        .or_else(|| catalog.search(typed, 1).into_iter().next());
    let Some(image) = found else {
        return Reply::private("No image of the catalog matches. `/image` completes as you type.");
    };
    show_image(image)
}

fn show_image(image: &Image) -> Reply {
    let mut facts: Vec<String> = Vec::new();
    facts.extend(image.download.as_ref().map(|d| text::size(d.size_bytes)));
    facts.extend(image.channel.as_ref().map(|c| c.replace('_', " ")));
    facts.extend(image.released.as_ref().map(|day| format!("released {day}")));
    let mut shown = format!("**{} {}**\n{}", image.title(), image.arch, facts.join(", "));
    if !image.usb_boot {
        shown.push_str("\nDoes not boot from a USB drive.");
    }
    if let Some(note) = &image.note {
        let _ = write!(shown, "\n{note}");
    }
    let page = image.official_page.as_ref().unwrap_or(&image.homepage);
    let Some(download) = &image.download else {
        let command = text::code_block("sh", "bonk write <disk> <file>");
        let _ = write!(
            shown,
            "\nDownloaded from the page of its publisher.\n{command}"
        );
        return Reply::public(shown).link("Publisher", page);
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
        .link("Publisher", page)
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
