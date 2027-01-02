// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::panic::{PanicHookInfo, set_hook};

fn place(panic: &PanicHookInfo<'_>) -> String {
    panic
        .location()
        .map_or_else(|| "an unknown place".to_owned(), ToString::to_string)
}

pub(crate) fn keep_their_text_out() {
    set_hook(Box::new(|panic| {
        tracing::error!(place = place(panic), "a panic");
    }));
}

#[cfg(test)]
mod tests {
    use std::panic::{catch_unwind, take_hook};
    use std::sync::{Arc, Mutex, PoisonError};

    use super::*;

    #[test]
    fn a_panic_is_told_by_its_place_alone() {
        let told = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&told);
        let usual = take_hook();
        set_hook(Box::new(move |panic| {
            kept.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(place(panic));
        }));
        let text = String::from("KX-7781");
        let caught = catch_unwind(|| assert!(text.is_empty(), "{text}"));
        set_hook(usual);
        let told = told.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(caught.is_err() && told.iter().any(|line| line.contains("panics.rs:")));
        assert!(
            !told.iter().any(|line| line.contains("KX-7781")),
            "{told:?}"
        );
    }
}
