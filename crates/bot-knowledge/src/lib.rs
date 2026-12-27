// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod codes;
mod examples;
mod install;
mod program;
mod reference;
mod report;

pub use codes::{Codes, ErrorCode};
pub use examples::{Example, Examples};
pub use install::{Install, InstallGuide};
pub use program::{Bonk, ReadError};
pub use reference::{Page, Reference};
pub use report::{DiskLine, Report};
