// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use super::options::Options;
use crate::ask::Ask;
use crate::reply::Reply;

pub(super) fn bonk(ask: &Ask, options: &Options<'_>) -> Reply {
    let Some(target) = options.member("member") else {
        return ask.refuse("bonk.none");
    };
    let key = if target.get() == ask.member {
        "bonk.self"
    } else {
        "bonk.other"
    };
    Reply::public(ask.fill(key, &[("author", &ask.member), ("target", &target)]))
}
