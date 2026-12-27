// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;
use std::time::Duration;

use bot_knowledge::Report;
use twilight_model::application::interaction::application_command::CommandData;

use crate::bot::Bot;
use crate::reply::Reply;
use crate::text;

const MAX_BYTES: u64 = 2 << 20;
const HOSTS: [&str; 2] = [
    "https://cdn.discordapp.com/",
    "https://media.discordapp.net/",
];

pub(super) async fn read(bot: &Bot, author: u64, data: &CommandData) -> Reply {
    let attachment = data
        .resolved
        .as_ref()
        .and_then(|resolved| resolved.attachments.values().next());
    let Some(attachment) = attachment else {
        return Reply::private("A file is expected.");
    };
    if attachment.size > MAX_BYTES {
        return Reply::private(format!("A report is {} at most.", text::size(MAX_BYTES)));
    }
    let url = attachment.url.clone();
    if !HOSTS.iter().any(|host| url.starts_with(host)) {
        return Reply::private("The file is not on Discord.");
    }
    if let Some(refusal) = bot.refusal(author) {
        return refusal;
    }
    let content = match tokio::task::spawn_blocking(move || download(&url)).await {
        Ok(Ok(content)) => content,
        Ok(Err(error)) => {
            tracing::warn!(%error, "a report is not downloaded");
            return Reply::private("Discord does not give the file. Send it again.");
        }
        Err(error) => {
            tracing::error!(%error, "a download failed");
            return Reply::private("The file is not read. The failure is recorded.");
        }
    };
    match Report::parse(&content) {
        Ok(report) => summarize(bot, &report),
        Err(error) => Reply::private(format!("Not readable: {error}.")),
    }
}

fn download(url: &str) -> Result<String, ureq::Error> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .https_only(true)
        .max_redirects(0)
        .build()
        .into();
    agent
        .get(url)
        .call()?
        .body_mut()
        .with_config()
        .limit(MAX_BYTES)
        .read_to_string()
}

fn summarize(bot: &Bot, report: &Report) -> Reply {
    let mut shown = format!("**bonk {}** on {}\n", report.version, report.system);
    if report.version != bot.knowledge.version {
        let _ = writeln!(shown, "The latest release is {}.", bot.knowledge.version);
    }
    let mut table = String::new();
    for disk in &report.disks {
        let _ = writeln!(
            table,
            "{}  {}  {}  {}\n    {}",
            disk.path,
            disk.model,
            text::size(disk.size_bytes),
            disk.bus,
            disk.verdict
        );
    }
    if table.is_empty() {
        shown.push_str("No physical disk in this report.\n");
    } else {
        shown.push_str(&text::code_block("text", &text::cut(&table, 1300)));
        shown.push('\n');
    }
    if report.hidden > 0 {
        let _ = writeln!(shown, "{} other disks are not shown.", report.hidden);
    }
    if let Some(error) = &report.error {
        let _ = writeln!(shown, "Enumeration failed: {}", text::cut(error, 200));
    }
    let mut reply = Reply::private(shown);
    for code in report.codes(&bot.knowledge.codes) {
        reply = reply.action(
            &format!("Explain {}", code.code),
            format!("explain:{}", code.code),
        );
    }
    reply
}
