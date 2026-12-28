// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use crate::support::{Fault, INVITE, Service, command, service};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use bot_core::moment;
use bot_store::Incident;
use serde_json::{Value, json};
use tower::ServiceExt;

fn catalog(sequence: u64, version: &str, digit: char) -> String {
    let image = json!({"id": "void-x86_64", "family": "void", "name": "Void <b>", "version": version, "arch": "x86_64",
        "channel": "stable", "homepage": "https://example.org/", "url": "https://example.org/void.iso?a=1&b=\"",
        "sha256": digit.to_string().repeat(64), "size_bytes": 1_000_000_000});
    json!({"sequence": sequence, "expires_unix": sequence + 1000, "families": [{"id": "void", "name": "Void"}], "images": [image]})
        .to_string()
}

async fn filled(name: &str) -> Result<(Service, u64), Fault> {
    let service = service(name).await?;
    let now = moment::now();
    service.bot.take_catalog(catalog(now - 60, "1", 'a'))?;
    service.bot.take_catalog(catalog(now, "2", 'b'))?;
    service.bot.store.note_incident(Incident {
        component: "github".to_owned(),
        started: now / 60 - 90,
        ended: Some(now / 60),
    });
    Ok((service, now))
}

fn links(page: &str) -> Vec<String> {
    let after = page.split("href=\"/").skip(1);
    let ends = after.filter_map(|rest| rest.split('"').next());
    ends.filter(|path| !path.ends_with(".png") && !path.ends_with(".ico"))
        .map(|path| format!("/{}", path.replace("&amp;", "&")))
        .collect()
}

#[tokio::test]
async fn every_link_of_every_page_answers() -> Result<(), Fault> {
    let (service, _) = filled("links").await?;
    let mut waiting = vec!["/map".to_owned(), "/404".to_owned()];
    let mut seen: Vec<String> = Vec::new();
    while let Some(path) = waiting.pop() {
        if seen.contains(&path) {
            continue;
        }
        let (status, body) = service.get(&path).await?;
        let expected = if path == "/404" {
            StatusCode::NOT_FOUND
        } else {
            StatusCode::OK
        };
        assert_eq!(status, expected, "{path}");
        assert!(!body.is_empty(), "{path}");
        if body.starts_with("<!doctype html>") {
            waiting.extend(links(&body));
        }
        seen.push(path);
    }
    for path in [
        "/errors/E1003",
        "/errors?page=2",
        "/machines/windows-laptop",
        "/cli/list",
        "/api",
    ] {
        assert!(
            seen.iter().any(|known| known == path),
            "{path} is linked nowhere"
        );
    }
    for path in [
        "/errors?page=99",
        "/cli/none",
        "/catalog/1",
        "/machines/none",
        "/errors/E9999",
    ] {
        assert_eq!(service.get(path).await?.0, StatusCode::NOT_FOUND, "{path}");
    }
    Ok(())
}

#[tokio::test]
async fn search_engines_find_every_listed_page_and_no_other() -> Result<(), Fault> {
    let (service, now) = filled("engines").await?;
    let (_, robots) = service.get("/robots.txt").await?;
    assert!(
        robots.contains("Allow: /\n")
            && robots.contains("Sitemap: https://example.org/sitemap.xml")
    );
    let (_, map) = service.get("/sitemap.xml").await?;
    assert!(map.contains(&format!("/catalog/{now}</loc><lastmod>")));
    let addresses = map.split("<loc>https://example.org").skip(1);
    let paths: Vec<&str> = addresses
        .filter_map(|rest| rest.split('<').next())
        .collect();
    assert!(paths.len() > 50 && !paths.contains(&"/cli/backup"));
    for path in paths {
        let (status, page) = service.get(path).await?;
        assert_eq!(status, StatusCode::OK, "{path}");
        let canonical = format!("<link rel=\"canonical\" href=\"https://example.org{path}\">");
        assert!(page.contains(&canonical), "{path}");
        assert!(page.contains("content=\"index, follow"), "{path}");
        let data = page
            .split("application/ld+json\">")
            .nth(1)
            .and_then(|rest| rest.split("</script>").next());
        let data: Value = serde_json::from_str(data.ok_or("no structured data")?)?;
        assert_eq!(
            data["@graph"][0]["url"],
            format!("https://example.org{path}")
        );
    }
    let quiet = self::service("quiet-site").await?;
    assert!(!quiet.get("/sitemap.xml").await?.1.contains("/incidents<"));
    for (service, path) in [(&service, "/cli/backup"), (&quiet, "/incidents")] {
        let (_, page) = service.get(path).await?;
        assert!(page.contains("content=\"noindex, follow\""), "{path}");
    }
    let year = moment::iso(moment::now())[..4].to_owned();
    let (_, feed) = quiet.get("/incidents.atom").await?;
    assert!(feed.contains(&format!("<updated>{year}")), "{feed}");
    Ok(())
}

#[tokio::test]
async fn a_publication_has_its_page_and_its_feed() -> Result<(), Fault> {
    let (service, now) = filled("publications").await?;
    let (_, page) = service.get(&format!("/catalog/{now}")).await?;
    assert!(
        page.contains("Void &lt;b&gt; 2")
            && page.contains("from 1 to 2")
            && page.contains(&"b".repeat(64))
            && page.contains("void.iso?a=1&amp;b=&quot;\"")
    );
    let (_, feed) = service.get("/catalog.atom").await?;
    assert!(feed.contains(&format!("<updated>{}</updated>", moment::iso(now))));
    let (_, feed) = service.get("/incidents.atom").await?;
    assert!(feed.contains("GitHub") && feed.contains("1 h 30 min"));
    let (_, page) = service.get("/incidents").await?;
    assert!(page.contains("GitHub") && page.contains("1 h 30 min"));
    Ok(())
}

#[tokio::test]
async fn every_answer_forbids_scripts_and_frames() -> Result<(), Fault> {
    let service = service("policy").await?;
    for path in ["/", "/api", "/nowhere", "/style.css"] {
        let request = Request::get(path).body(Body::empty())?;
        let answer = service.router.clone().oneshot(request).await?;
        let policy = answer.headers()["content-security-policy"].to_str()?;
        assert!(policy.starts_with("default-src 'none'"), "{path}: {policy}");
        assert!(!policy.contains("unsafe") && policy.contains("frame-ancestors 'none'"));
        assert_eq!(answer.headers()["x-content-type-options"], "nosniff");
    }
    Ok(())
}

#[tokio::test]
async fn an_example_is_played_for_the_page_of_its_command() -> Result<(), Fault> {
    let service = service("examples").await?;
    let (_, page) = service.get("/cli/list").await?;
    assert!(
        page.contains("$ bonk list")
            && page.contains("SanDisk Ultra")
            && page.contains("Exit code 0.")
    );
    let (_, page) = service.get("/errors/E2006").await?;
    assert!(page.contains("<code>") && !page.contains('`'), "{page}");
    let (_, page) = service.get("/cli/backup").await?;
    assert!(page.contains("This page has no example"));
    Ok(())
}

#[tokio::test]
async fn the_api_answers_about_the_catalog() -> Result<(), Fault> {
    let (service, now) = filled("catalog-api").await?;
    let read = async |path: &str| -> Result<Value, Fault> {
        Ok(serde_json::from_str(&service.get(path).await?.1)?)
    };
    let images = read("/api/images?system=void&arch=x86_64").await?;
    assert_eq!(
        (images["count"].clone(), images["sequence"].clone()),
        (json!(1), json!(now))
    );
    assert_eq!(read("/api/images?arch=riscv64").await?["count"], 0);
    let official = read(&format!("/api/hash/{}", "B".repeat(64))).await?;
    assert_eq!(official["result"]["verdict"], "official");
    let former = read(&format!("/api/hash/{}", "a".repeat(64))).await?;
    assert_eq!(former["result"]["replaced_in"], now);
    assert_eq!(
        read(&format!("/api/hash/{}", "c".repeat(64))).await?["result"]["verdict"],
        "unknown"
    );
    let expired = catalog(now + 1, "2", 'b').replace("expires_unix", "was_unix");
    service.bot.take_catalog(expired)?;
    let old = read(&format!("/api/hash/{}", "b".repeat(64))).await?;
    assert_eq!(old["result"]["verdict"], "expired");
    assert_eq!(
        service.get("/api/hash/abc").await?.0,
        StatusCode::BAD_REQUEST
    );
    let long = format!("/api/images?text={}", "a".repeat(101));
    for wrong in ["/api/images?color=red", &long] {
        assert_eq!(service.get(wrong).await?.0, StatusCode::BAD_REQUEST);
    }
    assert_eq!(
        read("/api/changes").await?["publications"][0]["sequence"],
        now
    );
    assert_eq!(
        read("/api/incidents").await?["incidents"][0]["part"],
        "github"
    );
    Ok(())
}

#[tokio::test]
async fn a_visitor_of_the_api_waits_and_the_others_do_not() -> Result<(), Fault> {
    let service = service("visitors").await?;
    let ask = async |address: &str| -> Result<StatusCode, Fault> {
        let request = Request::get("/api/incidents").header("cf-connecting-ip", address);
        let answer = service
            .router
            .clone()
            .oneshot(request.body(Body::empty())?)
            .await?;
        if answer.status() == StatusCode::TOO_MANY_REQUESTS {
            assert!(answer.headers().contains_key("retry-after"));
        }
        let status = answer.status();
        to_bytes(answer.into_body(), 1 << 20).await?;
        Ok(status)
    };
    let mut last = StatusCode::OK;
    for _ in 0..62 {
        last = ask("192.0.2.1").await?;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(ask("192.0.2.2").await?, StatusCode::OK);
    Ok(())
}

#[tokio::test]
async fn the_api_counts_commands_without_their_text() -> Result<(), Fault> {
    let service = service("api").await?;
    let options = [("command", "list --all")];
    service.interact(&command(424_242, "run", &options)).await?;
    let (_, body) = service.get("/api").await?;
    assert!(!body.contains("424242") && !body.contains("--all"));
    let api: Value = serde_json::from_str(&body)?;
    assert_eq!(api["commands_by_name"]["run"], 1);
    assert_eq!(api["commands_last_day"][23], 1);
    assert_eq!(api["commands_all_time"], 1);
    assert_eq!(api["servers"], 0);
    assert!(api["answer_ms"]["median"].is_number());
    let (_, badge) = service.get("/badge/commands.svg").await?;
    assert!(badge.contains("aria-label=\"Commands: 1\""));
    let (_, usage) = service.get("/usage").await?;
    assert!(usage.contains("1 command since 20"));
    assert!(service.get("/badge.svg").await?.1.contains("Bot: offline"));
    let (_, page) = service.get("/?period=30d").await?;
    assert!(page.contains("Commands per day, 1 in 30 days"));
    let (status, body) = service.get("/ping").await?;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert!(body.contains("disconnected"));
    Ok(())
}

#[tokio::test]
async fn the_reference_comes_from_the_program() -> Result<(), Fault> {
    let service = service("reference").await?;
    let (_, body) = service.get("/api/cli").await?;
    let reference: Value = serde_json::from_str(&body)?;
    assert_eq!(reference["bonk"], service.bot.knowledge.version.as_str());
    assert_eq!(reference["commands"][0]["command"], "list");
    Ok(())
}

#[tokio::test]
async fn nothing_is_told_of_a_catalog_that_is_not_loaded() -> Result<(), Fault> {
    let service = service("no-catalog").await?;
    let hash = format!("/api/hash/{}", "a".repeat(64));
    for path in ["/api/images", &hash] {
        let (status, body) = service.get(path).await?;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}: {body}");
        assert!(body.contains("no catalog is loaded"), "{path}: {body}");
    }
    let api: Value = serde_json::from_str(&service.get("/api").await?.1)?;
    assert_eq!(api["catalog"]["sequence"], Value::Null);
    let (_, page) = service.get("/versions").await?;
    for name in ["Catalog", "Catalog valid until"] {
        let row = format!("<dt>{name}</dt><dd><code>no data</code></dd>");
        assert!(page.contains(&row), "{page}");
    }
    let (_, page) = service.get("/").await?;
    for name in ["Catalog published", "Images, dead links"] {
        let row = format!("<dt>{name}</dt><dd>no data</dd>");
        assert!(page.contains(&row), "{page}");
    }
    service.bot.take_catalog(catalog(moment::now(), "1", 'a'))?;
    for path in ["/api/images", &hash] {
        assert_eq!(service.get(path).await?.0, StatusCode::OK, "{path}");
    }
    Ok(())
}

#[tokio::test]
async fn a_date_or_a_total_is_in_the_body_of_its_page_alone() -> Result<(), Fault> {
    let service = service("dates").await?;
    for (path, expected) in [
        ("/terms", "effective from 20"),
        ("/privacy", "effective from 20"),
        ("/usage", "0 commands since 20"),
    ] {
        let (_, page) = service.get(path).await?;
        assert_eq!(page.matches(expected).count(), 1, "{path}: {page}");
        let title = page.split("<div class=\"title\">").nth(1);
        let body = title.and_then(|rest| rest.split_once("</div>"));
        let (_, body) = body.ok_or("no title")?;
        assert!(body.contains(expected), "{path}: {page}");
    }
    Ok(())
}

#[tokio::test]
async fn the_invitation_shows_only_when_the_server_is_open() -> Result<(), Fault> {
    let closed = service("closed-server").await?;
    let (_, page) = closed.get("/join").await?;
    assert!(page.contains("No invitation") && page.contains("noindex"));
    assert!(!closed.get("/sitemap.xml").await?.1.contains("/join"));
    let open = service("open-server").await?;
    let request = Request::get("/join").body(Body::empty())?;
    let answer = open.router.clone().oneshot(request).await?;
    assert!(!answer.headers().contains_key("refresh"));
    let page = to_bytes(answer.into_body(), 1 << 20).await?;
    let page = String::from_utf8(page.to_vec())?;
    assert!(page.contains(INVITE) && page.contains("og:image"));
    assert!(open.get("/sitemap.xml").await?.1.contains("/join"));
    let (_, page) = open.get("/").await?;
    assert!(page.contains("href=\"/join\">Join the server</a>"));
    assert!(page.contains("client_id=100"));
    assert!(!closed.get("/").await?.1.contains("Add to your server"));
    Ok(())
}
