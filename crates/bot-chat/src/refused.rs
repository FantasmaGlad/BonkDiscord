// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use twilight_http::api_error::ApiError;
use twilight_http::error::{Error, ErrorType};

pub(crate) type Sent<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub(crate) const UNKNOWN_CHANNEL: u64 = 10_003;
const UNKNOWN_SERVER: u64 = 10_004;
pub(crate) const UNKNOWN_MESSAGE: u64 = 10_008;
const MISSING_ACCESS: u64 = 50_001;
const MISSING_PERMISSIONS: u64 = 50_013;
const UNKNOWN_USER: u64 = 10_013;
const CLOSED_MESSAGES: u64 = 50_007;
const INVALID_RECIPIENT: u64 = 50_033;
const NO_COMMON_SERVER: u64 = 50_278;
const EXPLICIT_CONTENT: u64 = 20_009;
const EMPTY_MESSAGE: u64 = 50_006;
const INVALID_BODY: u64 = 50_035;
const HARMFUL_LINK: u64 = 240_000;

pub(crate) fn code(error: &Error) -> Option<u64> {
    match error.kind() {
        ErrorType::Response {
            error: ApiError::General(refusal),
            ..
        } => Some(refusal.code),
        _ => None,
    }
}

pub(crate) fn is_refusal(error: &Error) -> bool {
    match error.kind() {
        ErrorType::Response { status, .. } => status.is_client_error(),
        _ => false,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrivateFailure {
    Unreachable,
    Unacceptable,
    Passing,
}

pub(crate) fn private_failure(error: &Error) -> PrivateFailure {
    match code(error) {
        Some(UNKNOWN_USER | CLOSED_MESSAGES | INVALID_RECIPIENT | NO_COMMON_SERVER) => {
            PrivateFailure::Unreachable
        }
        Some(EXPLICIT_CONTENT | EMPTY_MESSAGE | INVALID_BODY | HARMFUL_LINK) => {
            PrivateFailure::Unacceptable
        }
        _ => PrivateFailure::Passing,
    }
}
