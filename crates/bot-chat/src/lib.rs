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
mod limiter;
mod mention;
pub mod moment;
mod publication;
mod refused;
mod reply;
mod settings;
mod text;
mod work;

pub use bot::{Bot, Knowledge, Parts};
pub use definitions::{ChatCommand, commands, listing};
pub use health::{Check, Component};
pub use interaction::respond;
pub use limiter::Limiter;
pub use mention::{answer_mention, listen};
pub use moment::hour_now;
pub use settings::{Channels, Roles, Settings};
