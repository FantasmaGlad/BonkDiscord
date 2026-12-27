// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_github::{Asset, Release};
use bot_knowledge::{Download, Edition};

use super::options::Options;
use crate::bot::Bot;
use crate::reply::Reply;
use crate::text;

const MAX_OTHERS: usize = 4;

fn edition(options: &Options<'_>) -> Edition {
    let named = options.text("edition").and_then(Edition::named);
    named.unwrap_or(Edition::Window)
}

pub(super) fn packages(bot: &Bot, options: &Options<'_>) -> Reply {
    let setup = &bot.knowledge.setup;
    let manager = options.text("manager").unwrap_or_default();
    let Some(package) = setup.package(manager) else {
        return Reply::private(format!(
            "Choose a manager from the list, or see {}.",
            setup.page
        ));
    };
    let wanted = edition(options);
    let (shown, commands) = match package.commands(wanted) {
        Some(commands) => (wanted, commands),
        None => match package.commands(Edition::CommandLine) {
            Some(commands) => (Edition::CommandLine, commands),
            None => return Reply::private("This manager has no package of Bonk."),
        },
    };
    let missing = if shown == wanted {
        ""
    } else {
        "\nThis manager has no package of the graphical app: `/download` gives its file."
    };
    let page = format!("{}/#{}", setup.page, package.anchor);
    Reply::public(format!(
        "**{}**\n{}\n{}{missing}",
        package.title,
        shown.title(),
        text::code_block(&package.shell, &commands)
    ))
    .link("Update and remove", &page)
}

pub(super) fn download(bot: &Bot, options: &Options<'_>) -> Reply {
    let setup = &bot.knowledge.setup;
    let Some(release) = bot.knowledge.release() else {
        return Reply::private("The latest release is not loaded. Try again in a minute.");
    };
    let platform = options.text("platform").unwrap_or_default();
    let Some(download) = setup.download(platform) else {
        return Reply::private("Choose a platform from the list.")
            .link("Release", &release.html_url);
    };
    let edition = edition(options);
    let cpu = options.text("arch").unwrap_or(&download.cpu);
    match find(&release, download, edition, cpu) {
        Some(asset) => show(bot, &release, download, (edition, cpu), asset),
        None => others(bot, &release, download, edition, cpu),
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

fn processor<'a>(bot: &'a Bot, cpu: &'a str) -> &'a str {
    bot.knowledge
        .setup
        .cpus
        .get(cpu)
        .map_or(cpu, String::as_str)
}

fn show(
    bot: &Bot,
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
        download.title,
        edition.title(),
        processor(bot, cpu),
        asset.name,
        text::size(asset.size)
    ))
    .link("Download", &asset.browser_download_url)
    .link("All files", &release.html_url)
}

fn others(bot: &Bot, release: &Release, download: &Download, edition: Edition, cpu: &str) -> Reply {
    let text = format!(
        "Bonk has no file for {} on this processor ({}). These exist:",
        download.title,
        processor(bot, cpu)
    );
    let found = download
        .cpus(edition)
        .filter_map(|cpu| Some((cpu, find(release, download, edition, cpu)?)));
    let reply = found
        .take(MAX_OTHERS)
        .fold(Reply::private(text), |reply, (cpu, asset)| {
            reply.link(cpu, &asset.browser_download_url)
        });
    reply.link("All files", &release.html_url)
}
