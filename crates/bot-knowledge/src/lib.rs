// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod codes;
mod examples;
mod guides;
mod program;
mod reference;
mod report;
mod setup;

pub use codes::{Codes, ErrorCode, Severity};
pub use examples::{Example, Examples};
pub use guides::{Guide, Guides};
pub use program::{Bonk, ReadError};
pub use reference::{Page, Reference};
pub use report::{DiskLine, Report};
pub use setup::{Download, Edition, Package, Setup};
