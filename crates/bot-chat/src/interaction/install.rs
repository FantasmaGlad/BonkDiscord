// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_github::{Asset, Release};
use bot_knowledge::{Download, Edition};

use super::options::Options;
use crate::announce;
use crate::ask::Ask;
use crate::reply::Reply;
use crate::text;

const MAX_OTHERS: usize = 4;

fn edition(options: &Options<'_>) -> Edition {
    let named = options.text("edition").and_then(Edition::named);
    named.unwrap_or(Edition::Window)
}

pub(super) fn release(ask: &Ask) -> Reply {
    match ask.bot.knowledge.release() {
        Some(release) => Reply::public(announce::describe(&release))
            .link(ask.text("release.link"), &release.html_url),
        None => ask.refuse("release.missing"),
    }
}

pub(super) fn packages(ask: &Ask, options: &Options<'_>) -> Reply {
    let setup = &ask.bot.knowledge.setup;
    let manager = options.text("manager").unwrap_or_default();
    let Some(package) = setup.package(manager) else {
        return Reply::private(ask.fill("packages.none", &[("page", &setup.page)]));
    };
    let wanted = edition(options);
    let (shown, commands) = match package.commands(wanted) {
        Some(commands) => (wanted, commands),
        None => match package.commands(Edition::CommandLine) {
            Some(commands) => (Edition::CommandLine, commands),
            None => return ask.refuse("packages.bonk"),
        },
    };
    let title = ask.language.data("manager", &package.id, &package.title);
    let mut text = format!(
        "**{title}**\n{}\n{}",
        name(ask, shown),
        text::code_block(&package.shell, &commands)
    );
    if shown != wanted {
        text = format!("{text}\n{}", ask.text("packages.app"));
    }
    let page = format!("{}/#{}", setup.page, package.anchor);
    Reply::public(text).link(ask.text("packages.link"), &page)
}

fn name(ask: &Ask, edition: Edition) -> &'static str {
    ask.text(&format!("edition.{}", edition.id()))
}

pub(super) fn download(ask: &Ask, options: &Options<'_>) -> Reply {
    let Some(release) = ask.bot.knowledge.release() else {
        return ask.refuse("release.missing");
    };
    let platform = options.text("platform").unwrap_or_default();
    let Some(download) = ask.bot.knowledge.setup.download(platform) else {
        return ask
            .refuse("download.platform")
            .link(ask.text("release.link"), &release.html_url);
    };
    let edition = edition(options);
    let cpu = options.text("arch").unwrap_or(&download.cpu);
    match find(&release, download, edition, cpu) {
        Some(asset) => show(ask, &release, download, (edition, cpu), asset),
        None => others(ask, &release, download, edition, cpu),
    }
}

fn find<'a>(
    release: &'a Release,
    download: &Download,
    edition: Edition,
    cpu: &str,
) -> Option<&'a Asset> {
    let version = release.tag_name.trim_start_matches('v');
    let name = download.file(edition, cpu, version)?;
    let found = release.assets.iter().find(|asset| asset.name == name);
    if found.is_none() {
        tracing::warn!(name, "a download is not in the latest release");
    }
    found
}

fn processor<'a>(ask: &'a Ask, cpu: &'a str) -> &'a str {
    let known = ask.bot.knowledge.setup.cpus.get(cpu);
    ask.language
        .data("cpu", cpu, known.map_or(cpu, String::as_str))
}

fn show(
    ask: &Ask,
    release: &Release,
    download: &Download,
    (edition, cpu): (Edition, &str),
    asset: &Asset,
) -> Reply {
    let hash = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"));
    let hash = hash.map_or_else(String::new, |hash| format!("\nSHA-256 `{hash}`"));
    Reply::public(format!(
        "**Bonk {}, {}**\n{}\n{}\n`{}`, {}{hash}",
        release.tag_name.trim_start_matches('v'),
        ask.language.data("platform", &download.id, &download.title),
        name(ask, edition),
        processor(ask, cpu),
        asset.name,
        text::size(asset.size, ask.language)
    ))
    .link(ask.text("download_link"), &asset.browser_download_url)
    .link(ask.text("all_files"), &release.html_url)
}

fn others(ask: &Ask, release: &Release, download: &Download, edition: Edition, cpu: &str) -> Reply {
    let platform = ask.language.data("platform", &download.id, &download.title);
    let values: [(&str, &dyn std::fmt::Display); 2] =
        [("platform", &platform), ("cpu", &processor(ask, cpu))];
    let text = ask.fill("download.none", &values);
    let found = download
        .cpus(edition)
        .filter_map(|cpu| Some((cpu, find(release, download, edition, cpu)?)));
    let reply = found
        .take(MAX_OTHERS)
        .fold(Reply::private(text), |reply, (cpu, asset)| {
            reply.link(cpu, &asset.browser_download_url)
        });
    reply.link(ask.text("all_files"), &release.html_url)
}
