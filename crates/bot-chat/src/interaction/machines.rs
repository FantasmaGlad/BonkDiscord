// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Write as _;

use crate::ask::Ask;
use crate::reply::Reply;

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
