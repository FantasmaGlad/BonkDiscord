// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use twilight_http::api_error::ApiError;
use twilight_http::error::{Error, ErrorType};

pub(crate) const UNKNOWN_CHANNEL: u64 = 10_003;
const UNKNOWN_SERVER: u64 = 10_004;
const MISSING_ACCESS: u64 = 50_001;
const MISSING_PERMISSIONS: u64 = 50_013;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    Gone,
    Refused,
    Passing,
}

pub(crate) fn failure(error: &Error) -> Failure {
    match code(error) {
        Some(UNKNOWN_CHANNEL | UNKNOWN_SERVER) => Failure::Gone,
        Some(MISSING_ACCESS | MISSING_PERMISSIONS) => Failure::Refused,
        _ => Failure::Passing,
    }
}
