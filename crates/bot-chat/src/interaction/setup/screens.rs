// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::fmt::Display;

use bot_catalog::Filter;
use bot_store::Subscription;
use bot_text::Language;
use twilight_model::channel::ChannelType;
use twilight_model::channel::message::component::{
    Component, Label, SelectDefaultValue, SelectMenu, SelectMenuOption, SelectMenuType, TextInput,
    TextInputStyle,
};
use twilight_model::http::interaction::{
    InteractionResponse, InteractionResponseData, InteractionResponseType,
};
use twilight_model::id::Id;

use super::MAX_SUBSCRIPTIONS;
use crate::ask::Ask;
use crate::delivery::Topic;
use crate::reply::{Reply, menu};

const SHOWN_FILTERS: usize = 12;
const LONGEST_LIST: u16 = 1000;

pub(super) fn channel(id: u64) -> String {
    format!("<#{id}>")
}

pub(super) fn role(id: u64) -> String {
    format!("<@&{id}>")
}

fn option(label: &str, value: &str) -> SelectMenuOption {
    SelectMenuOption {
        default: false,
        description: None,
        emoji: None,
        label: label.chars().take(100).collect(),
        value: value.to_owned(),
    }
}

fn filter(ask: &Ask, text: &str) -> String {
    let filters = Filter::decode(text);
    if filters.is_empty() {
        return ask.text("setup.every").to_owned();
    }
    let catalog = ask.bot.knowledge.catalog();
    let name = |filter: &Filter| {
        let system = match &filter.system {
            Some(id) => catalog.family(id).map_or(id.clone(), |f| f.name.clone()),
            None => ask.text("setup.every").to_owned(),
        };
        let arch = filter.arch.iter().map(|arch| format!(" {arch}"));
        arch.fold(system, |name, arch| name + &arch)
    };
    let mut names: Vec<String> = filters.iter().take(SHOWN_FILTERS).map(name).collect();
    if filters.len() > SHOWN_FILTERS {
        names.push(format!("+{}", filters.len() - SHOWN_FILTERS));
    }
    names.join(", ")
}

fn topic(ask: &Ask, own: &Subscription) -> &'static str {
    ask.text(&format!("topic.{}", own.topic))
}

fn detail(ask: &Ask, own: &Subscription) -> String {
    if own.topic == Topic::Catalog.id() {
        filter(ask, &own.filter)
    } else {
        ask.text("setup.detail").to_owned()
    }
}

fn line(ask: &Ask, own: &Subscription) -> String {
    let role = own.role.map(role);
    let role = role.map(|role| ask.fill("setup.role", &[("role", &role)]));
    let values: [(&str, &dyn Display); 4] = [
        ("topic", &topic(ask, own)),
        ("channel", &channel(own.channel)),
        ("role", &role.unwrap_or_default()),
        ("filter", &detail(ask, own)),
    ];
    let mut shown = ask.fill("setup.line", &values);
    if let Some(reason) = &own.paused {
        let reason = ask.text(&format!("pause.{reason}"));
        shown = format!(
            "{shown}\n> {}",
            ask.fill("setup.paused", &[("reason", &reason)])
        );
    }
    shown
}

pub(super) fn home(ask: &Ask, notice: Option<&str>) -> Reply {
    let server = ask.server.unwrap_or_default();
    let own = ask.bot.store.subscriptions(server);
    let spoken = super::language(ask);
    let name = spoken.text("format.language");
    let mut lines: Vec<String> = notice
        .map(|notice| format!("{notice}\n"))
        .into_iter()
        .collect();
    lines.push(format!("**{}**", ask.text("setup.title")));
    lines.push(ask.fill("setup.language", &[("language", &name)]));
    if own.is_empty() {
        lines.push(ask.text("setup.none").to_owned());
    } else {
        lines.push(format!("\n**{}**", ask.text("setup.list")));
        lines.extend(own.iter().map(|own| line(ask, own)));
    }
    let mut reply = Reply::private(lines.join("\n"));
    if own.len() < MAX_SUBSCRIPTIONS {
        let topics = Topic::ALL.iter().map(|topic| topic.id());
        let topics = topics.map(|id| option(ask.text(&format!("topic.{id}")), id));
        reply = reply.choose("setup:add", ask.text("setup.add"), topics.collect());
    }
    if !own.is_empty() {
        let known = own.iter().zip(1..).map(|(own, number)| {
            let label = format!("{number}. {}, {}", topic(ask, own), detail(ask, own));
            option(&label, &own.id.to_string())
        });
        reply = reply.choose("setup:change", ask.text("setup.change"), known.collect());
    }
    let languages = Language::all().map(|language| SelectMenuOption {
        default: language == spoken,
        ..option(language.text("format.language"), language.id())
    });
    let hint = ask.text("setup.language_hint");
    let reply = reply.choose("setup:language", hint, languages.collect());
    reply.action(ask.text("setup.data"), "setup:data".to_owned())
}

pub(super) fn draft(ask: &Ask, own: &Subscription, notice: Option<&str>) -> Reply {
    let mut lines: Vec<String> = notice
        .map(|notice| format!("{notice}\n"))
        .into_iter()
        .collect();
    lines.push(format!("**{}**", topic(ask, own)));
    lines.push(match own.channel {
        0 => ask.text("draft.channel_none").to_owned(),
        id => ask.fill("draft.channel", &[("channel", &channel(id))]),
    });
    lines.push(match own.role {
        None => ask.text("draft.role_none").to_owned(),
        Some(id) => ask.fill("draft.role", &[("role", &role(id))]),
    });
    let picks_systems = own.topic == Topic::Catalog.id();
    if picks_systems {
        let shown = filter(ask, &own.filter);
        lines.push(ask.fill("draft.systems", &[("filter", &shown)]));
    }
    let channels = SelectMenu {
        channel_types: Some(vec![ChannelType::GuildText, ChannelType::GuildAnnouncement]),
        default_values: Id::new_checked(own.channel)
            .map(|id| vec![SelectDefaultValue::Channel(id)]),
        kind: SelectMenuType::Channel,
        ..menu("setup:channel", ask.text("draft.channel_hint"))
    };
    let role = own.role.and_then(Id::new_checked);
    let roles = SelectMenu {
        default_values: role.map(|id| vec![SelectDefaultValue::Role(id)]),
        kind: SelectMenuType::Role,
        min_values: Some(0),
        max_values: Some(1),
        ..menu("setup:role", ask.text("draft.role_hint"))
    };
    let mut reply = Reply::private(lines.join("\n")).pick(channels).pick(roles);
    if picks_systems {
        reply = reply.action(ask.text("draft.systems_button"), "setup:systems".to_owned());
    }
    if own.channel != 0 {
        reply = reply
            .action(ask.text("draft.save"), "setup:save".to_owned())
            .action(ask.text("draft.try"), "setup:try".to_owned());
    }
    if own.id != 0 {
        reply = reply.action(ask.text("draft.remove"), "setup:remove".to_owned());
    }
    reply.action(ask.text("setup.back"), "setup:home".to_owned())
}

pub(super) fn sure(ask: &Ask, question: &str, yes: &str, action: &str, back: &str) -> Reply {
    Reply::private(question)
        .action(yes, format!("setup:{action}"))
        .action(ask.text("setup.back"), format!("setup:{back}"))
}

pub(super) fn systems(ask: &Ask, own: &Subscription) -> InteractionResponse {
    let known = Filter::decode(&own.filter);
    let known = if known.is_empty() {
        String::new()
    } else {
        let catalog = ask.bot.knowledge.catalog();
        let name = |filter: &Filter| {
            let system = filter.system.as_deref();
            let system = system.map(|id| catalog.family(id).map_or(id, |family| &family.name));
            let parts = [system, filter.arch.as_deref()];
            parts.into_iter().flatten().collect::<Vec<_>>().join(" ")
        };
        known.iter().map(name).collect::<Vec<_>>().join(", ")
    };
    #[allow(deprecated)]
    let input = TextInput {
        custom_id: "systems".to_owned(),
        id: None,
        label: None,
        max_length: Some(LONGEST_LIST),
        min_length: None,
        placeholder: None,
        required: Some(false),
        style: TextInputStyle::Paragraph,
        value: (!known.is_empty()).then_some(known),
    };
    let label = Label {
        component: Box::new(Component::TextInput(input)),
        description: Some(ask.text("draft.systems_help").to_owned()),
        id: None,
        label: ask.text("draft.systems_label").to_owned(),
    };
    InteractionResponse {
        kind: InteractionResponseType::Modal,
        data: Some(InteractionResponseData {
            components: Some(vec![Component::Label(label)]),
            custom_id: Some("setup:typed".to_owned()),
            title: Some(ask.text("draft.systems_title").to_owned()),
            ..InteractionResponseData::default()
        }),
    }
}
