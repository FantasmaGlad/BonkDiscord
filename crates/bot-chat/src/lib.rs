// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

mod announce;
mod ask;
mod bot;
mod cause;
mod claim;
mod codes;
mod contribute;
mod definitions;
mod delivery;
mod digest;
mod followers;
mod gateway;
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
pub use cause::cause;
pub use codes::answer_codes;
pub use definitions::{ChatCommand, Commands, commands, listing};
pub use gateway::listen;
pub use interaction::respond;
pub use mention::answer_mention;
pub use settings::{Channels, Roles, Settings};
