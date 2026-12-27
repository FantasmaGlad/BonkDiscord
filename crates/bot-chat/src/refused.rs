// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use twilight_http::api_error::ApiError;
use twilight_http::error::{Error, ErrorType};

pub(crate) const UNKNOWN_CHANNEL: u64 = 10_003;
pub(crate) const UNKNOWN_MEMBER: u64 = 10_007;
pub(crate) const CLOSED_MESSAGES: [u64; 2] = [50_007, 50_278];

pub(crate) fn code(error: &Error) -> Option<u64> {
    match error.kind() {
        ErrorType::Response {
            error: ApiError::General(refusal),
            ..
        } => Some(refusal.code),
        _ => None,
    }
}
