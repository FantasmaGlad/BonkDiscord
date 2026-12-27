// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use twilight_model::application::interaction::application_command::{
    CommandData, CommandOptionValue,
};
use twilight_model::id::Id;
use twilight_model::id::marker::UserMarker;

pub(crate) struct Options<'a>(&'a CommandData);

impl<'a> Options<'a> {
    pub(crate) fn new(data: &'a CommandData) -> Self {
        Self(data)
    }

    fn value(&self, name: &str) -> Option<&'a CommandOptionValue> {
        self.0
            .options
            .iter()
            .find(|option| option.name == name)
            .map(|option| &option.value)
    }

    pub(crate) fn text(&self, name: &str) -> Option<&'a str> {
        match self.value(name)? {
            CommandOptionValue::String(text) => Some(text),
            _ => None,
        }
    }

    pub(crate) fn number(&self, name: &str) -> Option<u64> {
        match self.value(name)? {
            CommandOptionValue::Integer(number) => u64::try_from(*number).ok(),
            _ => None,
        }
    }

    pub(crate) fn member(&self, name: &str) -> Option<Id<UserMarker>> {
        match self.value(name)? {
            CommandOptionValue::User(id) => Some(*id),
            _ => None,
        }
    }
}
