// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

#![no_main]

use bot_github::{Event, is_signed};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|input: (u8, &str, &[u8])| {
    let (kind, header, body) = input;
    let name = ["issues", "pull_request", "release", "workflow_run"][usize::from(kind % 4)];
    let _ = Event::parse(name, body);
    assert!(!is_signed(b"secret", header, body));
});
