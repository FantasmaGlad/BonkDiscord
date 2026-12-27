// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod codes;
mod examples;
mod program;
mod reference;
mod report;
mod setup;

pub use codes::{Codes, ErrorCode};
pub use examples::{Example, Examples};
pub use program::{Bonk, ReadError};
pub use reference::{Page, Reference};
pub use report::{DiskLine, Report};
pub use setup::{Download, Edition, Package, Setup};
