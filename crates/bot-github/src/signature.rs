// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

#[must_use]
pub fn is_signed(secret: &[u8], header: &str, body: &[u8]) -> bool {
    let Some(expected) = header.strip_prefix("sha256=").and_then(decode) else {
        return false;
    };
    let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(secret) else {
        return false;
    };
    mac.update(body);
    mac.verify_slice(&expected).is_ok()
}

fn decode(text: &str) -> Option<Vec<u8>> {
    if text.len() != 64 || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &[u8] = b"It's a Secret to Everybody";
    const BODY: &[u8] = b"Hello, World!";
    const SIGNATURE: &str =
        "sha256=757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17";

    #[test]
    fn the_published_example_of_github_is_accepted() {
        assert!(is_signed(SECRET, SIGNATURE, BODY));
    }

    #[test]
    fn anything_else_is_refused() {
        assert!(!is_signed(SECRET, SIGNATURE, b"Hello, World?"));
        assert!(!is_signed(b"other", SIGNATURE, BODY));
        assert!(!is_signed(SECRET, "sha256=", BODY));
        assert!(!is_signed(SECRET, &SIGNATURE[7..], BODY));
        assert!(!is_signed(SECRET, "sha256=zz", BODY));
    }
}
