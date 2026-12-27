// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

#![no_main]

use bot_simulation::Script;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    if let Ok(script) = Script::parse(text) {
        assert!(!script.lines().is_empty() && script.lines().len() <= 6);
        for word in script.lines().iter().flatten() {
            assert_ne!(word.split('=').next(), Some("--fixture"));
            assert!(!word.contains('\0'));
        }
    }
});
