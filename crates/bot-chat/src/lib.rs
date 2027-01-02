// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod announce;
mod ask;
mod bot;
mod claim;
mod codes;
mod contribute;
mod definitions;
mod delivery;
mod digest;
mod followers;
mod health;
mod interaction;
mod mention;
mod plan;
mod presence;
mod publication;
mod refused;
mod reply;
mod settings;
mod text;
mod tutorials;

pub use bot::{Bot, Parts};
pub use codes::answer_codes;
pub use definitions::{ChatCommand, Commands, commands, listing};
pub use interaction::respond;
pub use mention::{answer_mention, listen};
pub use settings::{Channels, Roles, Settings};
