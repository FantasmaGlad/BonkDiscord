// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use bot_knowledge::Report;
use twilight_model::application::interaction::application_command::CommandData;

use super::attachment;
use crate::ask::Ask;
use crate::reply::Reply;
use crate::text;

const MAX_BYTES: u64 = 2 << 20;

pub(super) async fn read(ask: &Ask, data: &CommandData) -> Reply {
    let content = match attachment::read(ask, data, MAX_BYTES).await {
        Ok(Some(content)) => content,
        Ok(None) => return ask.refuse("diagnose.attach"),
        Err(refusal) => return *refusal,
    };
    match Report::parse(&content) {
        Ok(report) => summarize(ask, &report),
        Err(error) => Reply::private(ask.fill("diagnose.wrong", &[("error", &error)])),
    }
}

fn disks(ask: &Ask, report: &Report) -> String {
    let mut table = String::new();
    for disk in &report.disks {
        let size = text::size(disk.size_bytes, ask.language);
        let _ = writeln!(
            table,
            "{}  {}  {size}  {}\n    {}",
            disk.path, disk.model, disk.bus, disk.verdict
        );
    }
    if table.is_empty() {
        ask.text("diagnose.no_disk").to_owned()
    } else {
        text::code_block("text", &text::cut(&text::unfenced(&table), 1300))
    }
}

fn summarize(ask: &Ask, report: &Report) -> Reply {
    let knowledge = &ask.bot.knowledge;
    let title = [
        ("version", &report.version as &dyn std::fmt::Display),
        ("system", &report.system),
    ];
    let mut lines = vec![ask.fill("diagnose.title", &title)];
    let latest = knowledge.release();
    let latest = latest.as_ref().map(|r| r.tag_name.trim_start_matches('v'));
    if let Some(latest) = latest.filter(|latest| *latest != report.version) {
        lines.push(ask.fill("diagnose.latest", &[("version", &latest)]));
    }
    lines.push(disks(ask, report));
    if report.hidden > 0 {
        lines.push(ask.language.count("diagnose.hidden", report.hidden));
    }
    if let Some(error) = &report.error {
        let error = text::cut(error, 200);
        lines.push(ask.fill("diagnose.error", &[("error", &error)]));
    }
    let mut reply = Reply::private(lines.join("\n"));
    for code in report.codes(&knowledge.codes) {
        reply = reply.action(
            &ask.fill("run.explain", &[("code", &code.code)]),
            format!("explain:{}", code.code),
        );
    }
    reply
}
