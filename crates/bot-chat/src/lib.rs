// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod announce;
mod bot;
mod contribute;
mod definitions;
mod digest;
mod followers;
mod health;
mod interaction;
mod mention;
mod publication;
mod refused;
mod reply;
mod settings;
mod text;

pub use bot::{Bot, Parts};
pub use definitions::{ChatCommand, commands, listing};
pub use interaction::respond;
pub use mention::{answer_mention, listen};
pub use settings::{Channels, Roles, Settings};
