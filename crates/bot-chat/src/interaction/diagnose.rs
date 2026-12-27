// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_knowledge::Report;
use twilight_model::application::interaction::application_command::CommandData;

use super::attachment;
use crate::bot::Bot;
use crate::reply::Reply;
use crate::text;

const MAX_BYTES: u64 = 2 << 20;

pub(super) async fn read(bot: &Bot, author: u64, data: &CommandData) -> Reply {
    let content = match attachment::read(bot, author, data, MAX_BYTES).await {
        Ok(Some(content)) => content,
        Ok(None) => return Reply::private("Attach the file that `bonk diagnose` writes."),
        Err(refusal) => return *refusal,
    };
    match Report::parse(&content) {
        Ok(report) => summarize(bot, &report),
        Err(error) => Reply::private(format!("This is no file of `bonk diagnose`: {error}.")),
    }
}

fn summarize(bot: &Bot, report: &Report) -> Reply {
    let mut shown = format!("**bonk {}** on {}\n", report.version, report.system);
    let latest = bot.knowledge.release();
    let latest = latest.as_ref().map(|r| r.tag_name.trim_start_matches('v'));
    if let Some(latest) = latest.filter(|latest| *latest != report.version) {
        let _ = writeln!(shown, "The latest release is {latest}.");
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
        let others = text::count(report.hidden, "other disk is", "other disks are");
        let _ = writeln!(shown, "{others} not shown.");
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
