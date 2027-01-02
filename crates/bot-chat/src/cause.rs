// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;

use tokio::task::JoinError;
use twilight_gateway::error::{ReceiveMessageError, ReceiveMessageErrorType};
use twilight_http::api_error::ApiError;
use twilight_http::error::ErrorType;

const STATIC: &str = "missing field `";

#[must_use]
pub fn cause(error: &(dyn Error + 'static)) -> String {
    let shown = if let Some(error) = error.downcast_ref::<serde_json::Error>() {
        return unreadable(error);
    } else if let Some(error) = error.downcast_ref::<JoinError>() {
        return bot_core::ended(error).to_owned();
    } else if let Some(ureq::Error::BadUri(_)) = error.downcast_ref() {
        "a wrong address".to_owned()
    } else if let Some(error) = error.downcast_ref::<twilight_http::Error>() {
        refusal(error.kind())
    } else if let Some(error) = error.downcast_ref::<ReceiveMessageError>() {
        received(error.kind()).to_owned()
    } else {
        error.to_string()
    };
    match error.source() {
        Some(source) => format!("{shown}: {}", cause(source)),
        None => shown,
    }
}

fn unreadable(error: &serde_json::Error) -> String {
    let shown = error.to_string();
    if shown.starts_with(STATIC) {
        return shown;
    }
    let (kind, line, column) = (error.classify(), error.line(), error.column());
    format!("{kind:?} error at line {line} column {column}")
}

fn refusal(kind: &ErrorType) -> String {
    match kind {
        ErrorType::Response { error, status, .. } => match error {
            ApiError::General(error) => format!("status {status}, code {}", error.code),
            _ => format!("status {status}"),
        },
        ErrorType::Parsing { .. } => "the answer is not readable".to_owned(),
        ErrorType::CreatingHeader { name, .. } => format!("the header {name} is not accepted"),
        ErrorType::RequestTimedOut => "no answer in time".to_owned(),
        ErrorType::Unauthorized => "the token is refused".to_owned(),
        ErrorType::Validation => "the request is not valid".to_owned(),
        _ => "the request failed".to_owned(),
    }
}

fn received(kind: &ReceiveMessageErrorType) -> &'static str {
    match kind {
        ReceiveMessageErrorType::Deserializing { .. } => "an unknown form",
        ReceiveMessageErrorType::Reconnect => "no connection",
        _ => "no reading",
    }
}

#[cfg(test)]
mod tests {
    use twilight_gateway::EventTypeFlags;

    use super::*;

    const SECRET: &str = "KX-7781";

    #[test]
    fn the_text_of_a_value_is_never_in_a_cause() {
        for wrong in [
            format!(r#"{{"id": "{SECRET}"}}"#),
            format!(r#"{{"id": "1", "kind": "{SECRET}"}}"#),
            format!("{{{SECRET}"),
        ] {
            let error = serde_json::from_str::<twilight_model::channel::Message>(&wrong);
            let shown = error.err().map(|error| cause(&error)).unwrap_or_default();
            assert!(!shown.is_empty() && !shown.contains(SECRET), "{shown}");
        }
    }

    #[test]
    fn an_event_without_a_form_is_named_without_its_text() {
        let event = format!("{{{SECRET}");
        let error = twilight_gateway::parse(event, EventTypeFlags::all());
        let shown = error.err().map(|error| cause(&error));
        assert_eq!(shown.as_deref(), Some("an unknown form"));
    }
}
