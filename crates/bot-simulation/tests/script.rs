// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_simulation::{Refusal, Script};

fn lines(text: &str) -> Result<Vec<String>, Refusal> {
    let script = Script::parse(text)?;
    Ok(script.lines().iter().map(|l| Script::shown(l)).collect())
}

#[test]
fn a_command_is_read_in_every_form_people_paste() {
    for text in [
        "list --all",
        "bonk list --all",
        "$ sudo bonk list --all",
        "`bonk list --all`",
        "```\nbonk list --all\n```",
        "```sh\n$ bonk list --all\n```",
        "try this ```bonk list --all``` please",
    ] {
        assert_eq!(
            lines(text),
            Ok(vec!["bonk list --all".to_owned()]),
            "{text}"
        );
    }
}

#[test]
fn quotes_keep_a_word_together() {
    assert_eq!(
        lines("write 'my disk' \"linux.iso\" --dry-run"),
        Ok(vec!["bonk write 'my disk' linux.iso --dry-run".to_owned()])
    );
    assert_eq!(lines("write 'my disk"), Err(Refusal::OpenQuote));
    assert_eq!(lines("list -\0=\0"), Err(Refusal::Control));
    assert_eq!(lines("list\t--all"), lines("list --all"));
}

#[test]
fn a_shell_is_refused() {
    for (text, found) in [
        ("list | cat", '|'),
        ("list; rm x", ';'),
        ("list && id", '&'),
        ("hash $(id)", '$'),
        ("list > out", '>'),
    ] {
        assert_eq!(lines(text), Err(Refusal::Shell(found)), "{text}");
    }
}

#[test]
fn what_cannot_be_simulated_says_why() {
    for text in ["catalog list", "diagnose", "gui", "serve", "burn linux.iso"] {
        assert!(
            matches!(lines(text), Err(Refusal::Unavailable { .. })),
            "{text}"
        );
    }
    for text in [
        "list --fixture=/etc/passwd",
        "list --fixture x",
        "write a --image debian",
        "list --catalog-url x",
        "list --proxy=x",
        "list --log-file x",
    ] {
        assert!(matches!(lines(text), Err(Refusal::Option { .. })), "{text}");
    }
    for text in [
        "write a https://example.org/a.iso",
        "hash HTTP://example.org/a",
    ] {
        assert_eq!(lines(text), Err(Refusal::Address), "{text}");
    }
    assert_eq!(lines("rm -rf /"), Err(Refusal::Command("rm".to_owned())));
}

#[test]
fn a_script_is_bounded() {
    assert_eq!(lines(""), Err(Refusal::Empty));
    assert_eq!(lines(&"list\n".repeat(7)), Err(Refusal::TooManyLines));
    assert_eq!(lines(&"a".repeat(1001)), Err(Refusal::TooLong));
}
