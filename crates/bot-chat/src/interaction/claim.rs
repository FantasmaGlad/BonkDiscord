// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_core::moment;

use crate::ask::Ask;
use crate::cause::cause;
use crate::claim::{Board, Claim, GIVE, Seat, TAKE};
use crate::refused::Sent;
use crate::reply::Reply;

#[derive(Debug, Clone, Copy)]
pub(super) enum Press {
    Take,
    Give,
}

pub(super) fn pressed(id: &str) -> Option<Press> {
    match id {
        TAKE => Some(Press::Take),
        _ => id.starts_with(GIVE).then_some(Press::Give),
    }
}

pub(super) async fn answer(ask: &Ask, press: Press, thread: Option<u64>) -> Reply {
    if let Some(refusal) = ask.refusal() {
        return refusal;
    }
    let posts = ask.bot.store.posts();
    let followed = |thread: &u64| posts.iter().any(|(_, post)| post.thread == *thread);
    let Some(thread) = thread.filter(followed) else {
        return ask.refuse("claim.closed");
    };
    let mut board = ask.bot.forum.lock().await;
    let done = match press {
        Press::Take => take(ask, &mut board, thread).await,
        Press::Give => give(ask, &mut board, thread).await,
    };
    done.unwrap_or_else(|error| {
        tracing::error!(error = cause(&*error), thread, "a claim is not written");
        ask.refuse("claim.silent")
    })
}

async fn take(ask: &Ask, board: &mut Board, thread: u64) -> Sent<Reply> {
    let bot = &ask.bot;
    let Some(mut card) = bot.card(thread).await? else {
        return Ok(ask.refuse("claim.closed"));
    };
    if let Some(claim) = card.claim {
        let end = claim.until();
        return Ok(Reply::private(if claim.member == ask.member {
            ask.fill("claim.yours", &[("end", &end)])
        } else {
            let member = claim.member;
            ask.fill("claim.taken", &[("member", &member), ("end", &end)])
        }));
    }
    bot.load_claims(board).await;
    let own = |seat: &Seat| seat.claim().is_some_and(|claim| claim.member == ask.member);
    let other = board.iter().find(|(_, seat)| own(seat));
    if let Some(other) = other.map(|(other, _)| *other)
        && own(&bot.read_again(board, other).await?)
    {
        return Ok(Reply::private(
            ask.fill("claim.another", &[("thread", &other)]),
        ));
    }
    let claim = Claim::new(ask.member, moment::now());
    card.claim = Some(claim);
    bot.write_claim(board, thread, &card).await?;
    let end = claim.until();
    Ok(Reply::private(ask.fill("claim.done", &[("end", &end)])))
}

async fn give(ask: &Ask, board: &mut Board, thread: u64) -> Sent<Reply> {
    let bot = &ask.bot;
    let Some(mut card) = bot.card(thread).await? else {
        return Ok(ask.refuse("claim.closed"));
    };
    let Some(claim) = card.claim.take() else {
        return Ok(ask.refuse("claim.free"));
    };
    if claim.member != ask.member && !ask.moderates {
        return Ok(ask.refuse("claim.other"));
    }
    bot.write_claim(board, thread, &card).await?;
    Ok(ask.refuse("claim.released"))
}
