// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_text::Language;

const HIDDEN_SPACE: char = '\u{200b}';
const FENCE: &str = "```";
const MARKUP: [char; 11] = ['\\', '*', '_', '~', '|', '`', '[', ']', '<', '>', '#'];

pub(crate) fn plain(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if MARKUP.contains(&c) {
            shown.push('\\');
        }
        shown.push(if c.is_control() { ' ' } else { c });
    }
    shown
}

pub(crate) fn notes(text: &str, limit: usize) -> String {
    let kept = cut(text, limit.saturating_sub(FENCE.len() + 1));
    if kept.matches(FENCE).count().is_multiple_of(2) {
        kept
    } else {
        format!("{kept}\n{FENCE}")
    }
}

pub(crate) fn foreign(text: &str, limit: usize) -> String {
    let text = text
        .replace("](", &format!("]{HIDDEN_SPACE}("))
        .replace("<@", &format!("<{HIDDEN_SPACE}@"));
    notes(&text, limit)
}

pub(crate) fn code_block(language: &str, text: &str) -> String {
    let safe = text.replace("```", &format!("`{HIDDEN_SPACE}`{HIDDEN_SPACE}`"));
    format!("```{language}\n{}\n```", safe.trim_end())
}

pub(crate) fn cut(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_owned();
    }
    let kept: String = text.chars().take(limit.saturating_sub(4)).collect();
    let end = kept.rfind('\n').filter(|at| *at > limit / 2);
    format!("{}\n...", kept[..end.unwrap_or(kept.len())].trim_end())
}

pub(crate) fn cell(text: &str, width: usize) -> String {
    let kept: String = text.chars().take(width).collect();
    format!("{kept:<width$}")
}

pub(crate) fn size(bytes: u64, language: Language) -> String {
    const UNITS: [(&str, u64); 4] = [
        ("T", 1_000_000_000_000),
        ("G", 1_000_000_000),
        ("M", 1_000_000),
        ("k", 1_000),
    ];
    let (point, byte) = match language {
        Language::English => (".", "B"),
        Language::French => (",", "o"),
    };
    for (unit, value) in UNITS {
        if bytes >= value {
            let tenths = bytes / (value / 10);
            return format!("{}{point}{} {unit}{byte}", tenths / 10, tenths % 10);
        }
    }
    format!("{bytes} {byte}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_cannot_be_closed_by_its_content() {
        let block = code_block("text", "a\n```\n@everyone\n");
        assert_eq!(block.matches("```").count(), 2);
    }

    #[test]
    fn foreign_text_hides_no_address_and_closes_its_block() {
        assert_eq!(plain("a *b* [c](d)\n<@1>"), r"a \*b\* \[c\](d) \<@1\>");
        let shown = foreign(
            &format!("[bonk](https://evil.example)\n```sh\n{}", "x\n".repeat(90)),
            100,
        );
        assert!(!shown.contains("](") && shown.ends_with("\n```"), "{shown}");
        assert!(shown.chars().count() <= 100);
        assert_eq!(notes("[a](b)", 100), "[a](b)");
    }

    #[test]
    fn a_cut_ends_on_a_line_and_counts_characters() {
        assert_eq!(cut("short", 10), "short");
        assert_eq!(cut("first line\nsecond line", 18), "first line\n...");
        assert!(cut(&"\u{e9}".repeat(50), 20).chars().count() <= 20);
    }

    #[test]
    fn sizes_are_decimal() {
        assert_eq!(size(999, Language::English), "999 B");
        assert_eq!(size(30_752_636_928, Language::English), "30.7 GB");
        assert_eq!(size(4_000_787_030_016, Language::French), "4,0 To");
    }
}
