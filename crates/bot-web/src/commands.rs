// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use bot_knowledge::{Example, Page as Reference};
use bot_simulation::COMMANDS;
use bot_text::Language;

use crate::examples::{Unplayed, play};
use crate::missing::missing;
use crate::page::{Page, escape, unmarked};
use crate::pager::{Pager, Turn};
use crate::{Shared, Site};

const SIZE: usize = 18;
const REFERENCE: &str = "https://bonk-os.app/commands/";

pub(crate) fn slug(command: &str) -> String {
    command.replace(' ', "-")
}

fn is_a_group(site: &Site, command: &str) -> bool {
    let start = format!("{command} ");
    let mut pages = site.bot.knowledge.reference.pages.iter();
    pages.any(|page| page.command.starts_with(&start))
}

pub(crate) fn has_example(site: &Site, command: &str) -> bool {
    site.bot.knowledge.examples.of(command).is_some()
}

pub(crate) async fn index(State(site): Shared, Query(turn): Query<Turn>) -> Response {
    let pages = site.bot.knowledge.reference.pages.iter();
    let pages: Vec<&Reference> = pages
        .filter(|page| !is_a_group(&site, &page.command))
        .collect();
    let Some(pager) = Pager::new("/cli", &turn, pages.len(), SIZE) else {
        return missing(&site);
    };
    let links: String = pager
        .cut(&pages)
        .iter()
        .map(|page| {
            format!(
                "<li><a href=\"/cli/{}\" title=\"{}\"><code>{}</code></a></li>",
                slug(&page.command),
                escape(&unmarked(&page.summary)),
                escape(&page.command)
            )
        })
        .collect();
    let refused: Vec<&str> = COMMANDS
        .iter()
        .filter(|rule| rule.refused.is_some())
        .map(|rule| rule.name)
        .collect();
    let body = format!(
        "<ul class=\"tiles\">{links}</ul>{}<p class=\"note\">Refused by the bot: {}.</p>",
        pager.links(),
        refused.join(", ")
    );
    let summary = format!(
        "The commands of Bonk {}. Those with an example show its output and exit code on a simulated machine.",
        site.bot.knowledge.version
    );
    let title = format!("Bonk commands{}", pager.suffix());
    Page::new(pager.path(), &title, &pager.summary(&summary), body)
        .render(&site)
        .into_response()
}

pub(crate) async fn shown(site: &Site, machine: &str, run: &str) -> String {
    let played = match play(site, machine, run).await {
        Ok(played) => played,
        Err(Unplayed::Refused(refusal)) => {
            return format!("<p>{}</p>", escape(&refusal.to_string()));
        }
        Err(Unplayed::Silent(_)) => {
            return "<p>The simulation does not answer. Try again in a moment.</p>".to_owned();
        }
    };
    format!(
        "<pre tabindex=\"0\">{}</pre><p class=\"note\">{} Run on the simulated machine <a href=\"/machines/{machine}\">{machine}</a>.</p>",
        escape(&played.transcript),
        bot_chat::ending(played.ending, Language::ENGLISH)
    )
}

fn usage(help: &str) -> &str {
    let mut lines = help.lines();
    lines
        .find_map(|line| line.strip_prefix("Usage: "))
        .unwrap_or_default()
}

pub(crate) async fn one(State(site): Shared, Path(name): Path<String>) -> Response {
    let mut pages = site.bot.knowledge.reference.pages.iter();
    let found = pages.find(|page| slug(&page.command) == name && !is_a_group(&site, &page.command));
    let Some(page) = found else {
        return missing(&site);
    };
    let example = site.bot.knowledge.examples.of(&page.command);
    let played = match example {
        Some(Example { machine, run, .. }) => shown(&site, machine, run).await,
        None => "<p>This page has no example.</p>".to_owned(),
    };
    let body = format!(
        "<p><code>{}</code></p>{played}<p class=\"note\">Every option: <a href=\"{REFERENCE}\">command reference on bonk-os.app</a>. On Discord: <code>/run</code>.</p>",
        escape(usage(&page.help))
    );
    let title = format!("bonk {}", page.command);
    let summary = format!("`{title}`: {}", page.summary);
    let page =
        Page::new(format!("/cli/{name}"), &title, &summary, body).under("/cli", "Bonk commands");
    let page = if example.is_some() {
        page
    } else {
        page.unlisted()
    };
    page.render(&site).into_response()
}
