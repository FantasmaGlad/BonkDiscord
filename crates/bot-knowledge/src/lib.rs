// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod catalog;
mod codes;
mod install;
mod program;
mod reference;
mod report;

pub use catalog::{Catalog, Download, Image};
pub use codes::{Codes, ErrorCode};
pub use install::{Install, InstallGuide};
pub use program::{Bonk, ReadError};
pub use reference::{Page, Reference};
pub use report::{DiskLine, Report};
