// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use bot_catalog::Catalog;
use bot_chat::answer_mention;
use serde_json::{Value, json};

use crate::support::{Fault, Service, command, interaction, is_private, service, text};
use crate::world::World;

const CATALOG: &str = r#"{"sequence":1,"families":[{"id":"debian","name":"Debian"}],"images":[{"id":"debian-13-x86_64","name":"Debian","family":"debian","version":"13",
    "arch":"x86_64","edition":"netinst","channel":"stable","note":"Needs a network.","released":"2026-01-01",
    "homepage":"https://www.debian.org","url":"https://example.org/debian.iso","sha256":"ab","size_bytes":700000000,"usb_boot":false},
    {"id":"windows-11-x86_64","name":"Windows","family":"windows","version":"11 retail","arch":"x86_64","edition":null,
    "channel":"stable","note":null,"released":"2021-10-05","homepage":"https://www.microsoft.com/windows/",
    "official_page":"https://www.microsoft.com/software-download/windows11","usb_boot":true}]}"#;

fn link(answer: &Value) -> Option<&str> {
    answer["data"]["components"][0]["components"][0]["url"].as_str()
}

#[tokio::test]
async fn every_lookup_answers() -> Result<(), Fault> {
    let service = service("lookups").await?;
    let options = |name: &'static str, value: &'static str| vec![(name, value)];
    for (name, options, expected) in [
        ("help", vec![], "`/run` Run a bonk command"),
        ("help", vec![], "@Bonk freebsd-desktop list --all\n```"),
        ("machines", vec![], "`windows-laptop`"),
        ("explain", options("code", "e3006"), "**E3006"),
        ("explain", options("code", "E9999"), "No Bonk error code"),
        (
            "packages",
            options("manager", "apt"),
            "sudo apt install bonk",
        ),
        (
            "packages",
            options("manager", "script"),
            "no package of the graphical app",
        ),
        (
            "packages",
            options("manager", "none"),
            "Choose a manager from the list",
        ),
        ("download", options("platform", "debian"), "not loaded"),
        ("release", vec![], "not loaded"),
        ("image", options("name", "debian"), "not loaded"),
        (
            "issue",
            options("repository", "secret"),
            "Choose a repository",
        ),
        ("unknown", vec![], "Reload Discord"),
    ] {
        let answer = service.interact(&command(1, name, &options)).await?;
        assert!(text(&answer).contains(expected), "{name}: {answer}");
    }
    let help = service.interact(&command(1, "help", &[])).await?;
    assert_eq!(link(&help), Some("https://example.org/cli/"));
    Ok(())
}

#[tokio::test]
async fn an_image_of_the_catalog_is_shown() -> Result<(), Fault> {
    let service = service("image").await?;
    service.bot.knowledge.set_catalog(Catalog::parse(CATALOG)?);
    let answer = service
        .interact(&command(1, "image", &[("name", "debian 13")]))
        .await?;
    for expected in [
        "Debian 13 netinst",
        "700.0 MB",
        "Does not boot from a USB",
        "Needs a network.",
    ] {
        assert!(text(&answer).contains(expected), "{expected}: {answer}");
    }
    let answer = service
        .interact(&command(1, "image", &[("name", "windows 11")]))
        .await?;
    assert!(text(&answer).contains("page of its publisher"), "{answer}");
    assert!(answer.to_string().contains("software-download/windows11"));
    let answer = service
        .interact(&command(1, "image", &[("name", "plan9")]))
        .await?;
    assert!(text(&answer).contains("No image") && is_private(&answer));
    Ok(())
}

#[tokio::test]
async fn an_issue_is_read_on_github() -> Result<(), Fault> {
    let (world, service) = World::open("issue").await?;
    let ask = |number: u64| {
        let options = json!([{"name": "number", "type": 4, "value": number}]);
        interaction(
            1,
            2,
            "0",
            json!({"id": "1", "type": 1, "name": "issue", "options": options}),
        )
    };
    world.github(
        "repos/nobody/Bonk/issues/7",
        json!({"number": 7, "title": "Keep awake", "body": null, "html_url": "https://example.org/7",
            "user": {"login": "ada", "type": "User"}, "state": "open"}),
    );
    let answer = service.interact(&ask(7)).await?;
    assert!(text(&answer).contains("Issue, open, by ada"), "{answer}");
    let answer = service.interact(&ask(8)).await?;
    assert!(text(&answer).contains("no issue or pull request #8"));
    for _ in 0..3 {
        service.interact(&ask(7)).await?;
    }
    let answer = service.interact(&ask(7)).await?;
    assert!(text(&answer).contains("Too many commands") && is_private(&answer));
    Ok(())
}

#[tokio::test]
async fn many_members_leave_github_to_the_hourly_pass() -> Result<(), Fault> {
    let (_, service) = World::open("quota").await?;
    let mut refused = 0;
    for member in 1..=20 {
        let options = json!([{"name": "number", "type": 4, "value": 8}]);
        let data = json!({"id": "1", "type": 1, "name": "issue", "options": options});
        let answer = service.interact(&interaction(member, 2, "0", data)).await?;
        refused += u32::from(text(&answer).contains("Too many GitHub lookups"));
    }
    assert_eq!(refused, 5);
    Ok(())
}

#[tokio::test]
async fn the_help_holds_every_command_in_every_language() -> Result<(), Fault> {
    let service = service("open-help").await?;
    for (locale, last) in [("en-US", "checks its hashes."), ("fr", "ses empreintes.")] {
        let mut asked = command(1, "help", &[]);
        asked["locale"] = json!(locale);
        let answer = service.interact(&asked).await?;
        let shown = text(&answer);
        assert!(shown.ends_with(last), "cut: {shown}");
        assert!(shown.contains("`/tutorial`") && shown.contains("`/stats`"));
    }
    Ok(())
}

fn on_message(name: &str, content: &str) -> Value {
    let message = json!({"id": "5", "channel_id": "50", "type": 0, "content": content,
        "timestamp": "2026-01-01T00:00:00.000000+00:00", "edited_timestamp": null, "tts": false,
        "mention_everyone": false, "mentions": [], "mention_roles": [], "attachments": [], "embeds": [], "pinned": false,
        "author": {"id": "2", "username": "bob", "avatar": null, "discriminator": "0"}});
    interaction(
        1,
        2,
        "0",
        json!({"id": "1", "type": 3, "name": name, "target_id": "5", "resolved": {"messages": {"5": message}}}),
    )
}

#[tokio::test]
async fn the_menu_of_a_message_reads_that_message() -> Result<(), Fault> {
    let service = service("menu").await?;
    let answer = service
        .interact(&on_message(
            "Run with Bonk",
            "try ```sh\n$ bonk list --all\n```",
        ))
        .await?;
    assert!(text(&answer).contains("Exit code 0."), "{answer}");
    let answer = service
        .interact(&on_message(
            "Explain error codes",
            "it says [E1003] and E3006",
        ))
        .await?;
    assert!(text(&answer).contains("E1003") && text(&answer).contains("E3006"));
    assert!(is_private(&answer));
    Ok(())
}

#[tokio::test]
async fn a_long_output_comes_as_a_file() -> Result<(), Fault> {
    let (world, service) = World::open("long").await?;
    let answer = service
        .interact(&command(1, "run", &[("command", "write --help")]))
        .await?;
    assert_eq!(answer["type"], 5, "{answer}");
    service
        .bot
        .work
        .finish(std::time::Duration::from_secs(5))
        .await;
    let expected = "PATCH /webhooks/100/t/messages/@original".to_owned();
    assert!(world.names().contains(&expected));
    Ok(())
}

#[tokio::test]
async fn backticks_never_close_the_block_of_an_output() -> Result<(), Fault> {
    let (world, service) = World::open("backticks").await?;
    let marks = "'``'".repeat(230);
    let line = format!("list {marks}'[here](https://evil.example)'");
    let answer = service
        .interact(&command(1, "run", &[("command", &line)]))
        .await?;
    assert_eq!(answer["type"], 5, "{answer}");
    service
        .bot
        .work
        .finish(std::time::Duration::from_secs(5))
        .await;
    let calls = world.take();
    let sent = calls[0].1.as_str().ok_or("no file is sent")?;
    let start = sent.find("\"content\":").ok_or("no content")? + 10;
    let content = serde_json::Deserializer::from_str(&sent[start..]);
    let content: Value = content.into_iter().next().ok_or("no content")??;
    let content = content.as_str().ok_or("no content")?;
    assert_eq!(content.matches("```").count(), 2, "{content}");
    assert!(content.contains("\n```\n") && content.contains("Exit code"));
    Ok(())
}

#[tokio::test]
async fn a_report_outside_discord_is_not_read() -> Result<(), Fault> {
    let service = service("report").await?;
    let file = |url: &str, size: u64| {
        let attachment =
            json!({"id": "6", "filename": "r.json", "url": url, "proxy_url": url, "size": size});
        let data = json!({"id": "1", "type": 1, "name": "diagnose", "options": [{"name": "file", "type": 11, "value": "6"}],
            "resolved": {"attachments": {"6": attachment}}});
        interaction(1, 2, "0", data)
    };
    let answer = service
        .interact(&file("http://169.254.169.254/latest", 10))
        .await?;
    assert!(text(&answer).contains("not hosted by Discord"), "{answer}");
    let large = service
        .interact(&file("https://cdn.discordapp.com/x", 9_000_000))
        .await?;
    assert!(text(&large).contains("larger than") && is_private(&large));
    for _ in 0..5 {
        service.bot.members.admit(1, std::time::Instant::now()).ok();
    }
    let often = service
        .interact(&file("https://cdn.discordapp.com/x", 10))
        .await?;
    assert!(text(&often).contains("Too many commands"), "{often}");
    Ok(())
}

#[tokio::test]
async fn a_bonk_is_verified() -> Result<(), Fault> {
    let service = service("bonk").await?;
    let hit = |target: &str| {
        let options = json!([{"name": "member", "type": 6, "value": target}]);
        interaction(
            1,
            2,
            "0",
            json!({"id": "1", "type": 1, "name": "bonk", "options": options}),
        )
    };
    let answer = service.interact(&hit("9")).await?;
    assert_eq!(text(&answer), "<@1> bonks <@9>. Verification: passed.");
    assert!(text(&service.interact(&hit("1")).await?).contains("themself"));
    Ok(())
}

fn said(author: u64, channel: &str, guild: &str, content: &str) -> Value {
    json!({"id": "5", "channel_id": channel, "guild_id": guild, "type": 0, "content": content,
        "timestamp": "2026-01-01T00:00:00.000000+00:00", "edited_timestamp": null, "tts": false,
        "mention_everyone": false, "mentions": [], "mention_roles": [], "attachments": [], "embeds": [], "pinned": false,
        "author": {"id": author.to_string(), "username": "bob", "avatar": null, "discriminator": "0", "bot": false}})
}

async fn mention(service: &Service, author: u64, channel: &str, guild: &str) -> Result<(), Fault> {
    let message = serde_json::from_value(said(author, channel, guild, "<@100>"))?;
    answer_mention(&service.bot, &message).await;
    Ok(())
}

#[tokio::test]
async fn a_crowd_of_members_does_not_fill_a_server() -> Result<(), Fault> {
    let (world, service) = World::open("mention-crowd").await?;
    for author in 1..=60 {
        mention(&service, author, &(1000 + author).to_string(), "200").await?;
    }
    let answered = world.names().len();
    assert!((20..=25).contains(&answered), "{answered}");
    mention(&service, 1, "50", "201").await?;
    assert_eq!(world.names().len(), 1, "another server is answered");
    Ok(())
}

#[tokio::test]
async fn a_channel_that_refuses_is_left_alone() -> Result<(), Fault> {
    let (world, service) = World::open("mention-refused").await?;
    let calls = |channel: &str| format!("POST /channels/{channel}/messages");
    world.fail(&calls("50"), 403, 50_013);
    world.fail(&calls("51"), 403, 50_001);
    world.fail(&calls("52"), 500, 0);
    for author in 1..=3 {
        for channel in ["50", "51", "52", "53"] {
            mention(&service, author, channel, "200").await?;
        }
    }
    let made = world.names();
    let asked = ["50", "51", "52", "53"].map(calls);
    let asked = asked.map(|call| made.iter().filter(|known| **known == call).count());
    assert_eq!(asked, [1, 1, 3, 3]);
    Ok(())
}

#[tokio::test]
async fn a_mention_runs_on_the_named_machine() -> Result<(), Fault> {
    let (world, service) = World::open("mention").await?;
    let message = |content: &str, bot: bool, guild: &str| {
        let mut said = said(2, "50", guild, content);
        said["author"]["bot"] = json!(bot);
        serde_json::from_value(said)
    };
    for (content, expected) in [
        ("<@100> list --all", "**Linux laptop**"),
        ("<@!100> windows-laptop list --all", "PhysicalDrive1"),
        ("<@100>", "Write a command after the mention"),
    ] {
        answer_mention(&service.bot, &message(content, false, "200")?).await;
        let calls = world.take();
        assert_eq!(calls[0].0, "POST /channels/50/messages");
        let sent = calls[0].1["content"].as_str().unwrap_or_default();
        assert!(sent.contains(expected), "{content}: {sent}");
        assert_eq!(calls[0].1["message_reference"]["message_id"], "5");
    }
    for ignored in [
        message("<@100> list", true, "200")?,
        message("<@100> list", false, "666")?,
        message("hello <@100>", false, "200")?,
    ] {
        answer_mention(&service.bot, &ignored).await;
    }
    assert!(world.names().is_empty());
    for _ in 0..9 {
        answer_mention(&service.bot, &message("<@100>", false, "200")?).await;
    }
    assert!(world.names().len() < 4, "a member cannot fill a channel");
    Ok(())
}

#[tokio::test]
async fn invitations_are_given_once_open() -> Result<(), Fault> {
    let closed = service("closed-invitations").await?;
    for (name, expected) in [("invite", "No invitation"), ("add", "Bonk server only")] {
        let answer = closed.interact(&command(1, name, &[])).await?;
        assert!(
            text(&answer).contains(expected) && is_private(&answer),
            "{answer}"
        );
    }
    let open = service("open-invitations").await?;
    let answer = open.interact(&command(1, "invite", &[])).await?;
    assert!(text(&answer).ends_with("\nhttps://example.org/join/") && !is_private(&answer));
    assert_eq!(link(&answer), Some("https://example.org/join/"));
    let answer = open.interact(&command(1, "add", &[])).await?;
    assert_eq!(
        link(&answer),
        Some("https://discord.com/oauth2/authorize?client_id=100")
    );
    Ok(())
}

#[tokio::test]
async fn a_download_is_a_file_of_the_latest_release() -> Result<(), Fault> {
    let (world, service) = World::open("download").await?;
    let asset = |name: &str| json!({"name": name, "size": 9_000_000, "digest": "sha256:ab", "browser_download_url": format!("https://example.org/{name}")});
    let assets = [
        asset("bonk_2.0.0-1_amd64.deb"),
        asset("bonk-cli_2.0.0-1_arm64.deb"),
        asset("bonk-2.0.0-macos-universal.dmg"),
        asset("bonk-cli-2.0.0-freebsd-x86_64.pkg"),
        asset("bonk-cli-2.0.0-freebsd-x86_64.tar.gz"),
    ];
    let release =
        json!({"tag_name": "v2.0.0", "html_url": "https://example.org/r", "assets": assets});
    world.github("repos/nobody/Bonk/releases/latest", release);
    service.bot.refresh_release().await;
    for (options, file) in [
        (vec![("platform", "debian")], "bonk_2.0.0-1_amd64.deb"),
        (
            vec![
                ("platform", "debian"),
                ("arch", "aarch64"),
                ("edition", "cli"),
            ],
            "bonk-cli_2.0.0-1_arm64.deb",
        ),
        (
            vec![("platform", "macos")],
            "bonk-2.0.0-macos-universal.dmg",
        ),
        (
            vec![("platform", "freebsd"), ("edition", "cli")],
            "bonk-cli-2.0.0-freebsd-x86_64.tar.gz",
        ),
    ] {
        let answer = service.interact(&command(1, "download", &options)).await?;
        let link = &answer["data"]["components"][0]["components"][0]["url"];
        assert_eq!(
            link,
            &json!(format!("https://example.org/{file}")),
            "{answer}"
        );
        assert!(text(&answer).contains("SHA-256 `ab`") && text(&answer).contains("9.0 MB"));
    }
    let absent = [("platform", "debian"), ("arch", "universal")];
    let answer = service.interact(&command(1, "download", &absent)).await?;
    assert!(is_private(&answer) && text(&answer).contains("These exist"));
    assert!(answer.to_string().contains("bonk_2.0.0-1_amd64.deb"));
    Ok(())
}
