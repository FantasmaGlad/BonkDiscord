// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;

use bot_catalog::{
    Catalog, Change, ChangeKind, Field, Publication, Query, Verdict, Wish, changes, sums,
};
use serde_json::{Value, json};

type Outcome = Result<(), Box<dyn Error>>;

fn hash(digit: char) -> String {
    digit.to_string().repeat(64)
}

fn image(family: &str, version: &str, arch: &str, digit: char) -> Value {
    json!({"id": format!("{family}-{version}-{arch}"), "family": family, "name": family.to_uppercase(),
        "version": version, "arch": arch, "channel": "stable", "homepage": "https://example.org/",
        "edition": "desktop", "desktop": "gnome", "kind": "live", "status": "online",
        "url": format!("https://example.org/{family}-{version}-{arch}.iso"), "sha256": hash(digit), "size_bytes": 2_000_000_000u64})
}

fn catalog(images: &[Value]) -> Result<Catalog, Box<dyn Error>> {
    let mut families: Vec<&str> = images.iter().filter_map(|i| i["family"].as_str()).collect();
    families.dedup();
    let families: Vec<Value> = families
        .into_iter()
        .map(|id| json!({"id": id, "name": id.to_uppercase(), "uses": if id == "mint" { json!(["office", "beginner"]) } else { json!(["office"]) }}))
        .collect();
    let content = json!({"sequence": 7, "families": families, "images": images,
        "taxonomy": {"uses": [{"id": "office", "en": "Office and everyday"}]}});
    Ok(Catalog::parse(&content.to_string())?)
}

fn kinds(changes: &[Change]) -> Vec<ChangeKind> {
    changes.iter().map(|change| change.kind).collect()
}

#[test]
fn a_new_version_replaces_the_one_of_its_slot() -> Outcome {
    let old = catalog(&[image("fedora", "43", "x86_64", 'a')])?;
    let new = catalog(&[image("fedora", "44", "x86_64", 'b')])?;
    let found = changes(&old, &new);
    assert_eq!(kinds(&found), [ChangeKind::Version]);
    assert_eq!(found[0].before.as_deref(), Some("43"));
    assert_eq!(found[0].was_sha256, Some(hash('a')));
    Ok(())
}

#[test]
fn an_older_version_that_enters_is_no_new_version() -> Outcome {
    let was = image("fedora", "44", "x86_64", 'a');
    let mut archived = image("fedora", "40", "x86_64", 'b');
    archived["channel"] = json!("archive");
    let found = changes(
        &catalog(std::slice::from_ref(&was))?,
        &catalog(&[was.clone(), archived])?,
    );
    assert_eq!(kinds(&found), [ChangeKind::Added]);
    Ok(())
}

#[test]
fn a_file_replaced_under_the_same_version_is_told_apart() -> Outcome {
    let was = image("debian", "13", "aarch64", 'a');
    let mut is = was.clone();
    is["sha256"] = json!(hash('b'));
    let found = changes(&catalog(&[was])?, &catalog(&[is])?);
    assert_eq!(kinds(&found), [ChangeKind::Hash]);
    assert_eq!(found[0].sha256, Some(hash('b')));
    Ok(())
}

#[test]
fn links_and_support_are_followed() -> Outcome {
    let was = image("debian", "13", "aarch64", 'a');
    let mut is = was.clone();
    is["status"] = json!("stale");
    is["channel"] = json!("end_of_life");
    let (old, new) = (catalog(&[was])?, catalog(&[is])?);
    let down = changes(&old, &new);
    assert_eq!(kinds(&down), [ChangeKind::Channel, ChangeKind::LinkDown]);
    assert_eq!(
        kinds(&changes(&new, &old)),
        [ChangeKind::Channel, ChangeKind::LinkBack]
    );
    assert_eq!(new.stale(), 1);
    assert!(changes(&old, &old).is_empty());
    Ok(())
}

#[test]
fn a_system_enters_and_leaves_once_whatever_its_images() -> Outcome {
    let mint = image("mint", "22", "x86_64", 'a');
    let two = [
        mint.clone(),
        image("void", "1", "x86_64", 'b'),
        image("void", "1", "aarch64", 'c'),
    ];
    let (one, more) = (catalog(&[mint])?, catalog(&two)?);
    assert_eq!(kinds(&changes(&one, &more)), [ChangeKind::SystemAdded]);
    assert_eq!(kinds(&changes(&more, &one)), [ChangeKind::SystemRemoved]);
    Ok(())
}

#[test]
fn filters_add_up_and_survive_their_text_form() -> Outcome {
    let known = catalog(&[
        image("debian", "13", "x86_64", 'a'),
        image("debian", "13", "aarch64", 'b'),
        image("fedora", "44", "aarch64", 'c'),
    ])?;
    let query = Query {
        system: Some("Debian".to_owned()),
        arch: Some("aarch64".to_owned()),
        usage: Some("office".to_owned()),
        max_gb: Some(2),
        text: "13 | gnome".to_owned(),
        ..Query::default()
    };
    let read = Query::decode(&query.encode()).ok_or("not readable")?;
    assert_eq!(read.text, "13   gnome");
    let query = Query {
        text: "13".to_owned(),
        ..read
    };
    let found: Vec<&str> = known.select(&query).iter().map(|i| i.id.as_str()).collect();
    assert_eq!(found, ["debian-13-aarch64"]);
    let smaller = Query {
        max_gb: Some(1),
        ..query
    };
    assert!(known.select(&smaller).is_empty());
    assert_eq!(known.select(&Query::default()).len(), 3);
    assert!(Query::decode("a|b").is_none());
    Ok(())
}

#[test]
fn the_values_of_a_filter_come_from_the_catalog() -> Outcome {
    let known = catalog(&[
        image("debian", "13", "aarch64", 'a'),
        image("fedora", "44", "aarch64", 'b'),
        image("fedora", "44", "x86_64", 'c'),
    ])?;
    let arch = known.values(Field::Arch, "");
    assert_eq!(
        arch[0],
        ("aarch64 (2 images)".to_owned(), "aarch64".to_owned())
    );
    assert_eq!(known.values(Field::System, "fed").len(), 1);
    assert_eq!(known.values(Field::Usage, "every")[0].1, "office");
    Ok(())
}

#[test]
fn a_hash_is_official_former_different_or_unknown() -> Outcome {
    let known = catalog(&[image("fedora", "44", "x86_64", 'b')])?;
    let old = catalog(&[image("fedora", "43", "x86_64", 'a')])?;
    let history = [Publication {
        sequence: 9,
        changes: changes(&old, &known),
    }];
    let text = format!(
        "{}  fedora-44-x86_64.iso\nSHA256 (iso/fedora-44-x86_64.iso) = {}\nold: {}\n{} *other.iso\n{0}\n",
        hash('B'),
        hash('c'),
        hash('a'),
        hash('d')
    );
    let read = sums(&text);
    assert_eq!(read.len(), 4);
    let verdicts: Vec<Verdict> = read.iter().map(|sum| known.verify(sum, &history)).collect();
    assert_eq!(verdicts[0], Verdict::Official(&known.images()[0]));
    assert_eq!(verdicts[1], Verdict::Different(&known.images()[0]));
    assert_eq!(
        verdicts[2],
        Verdict::Former {
            title: "FEDORA 43 desktop x86_64".to_owned(),
            sequence: 9
        }
    );
    assert_eq!(verdicts[3], Verdict::Unknown);
    assert!(sums(&"a".repeat(128)).is_empty());
    Ok(())
}

#[test]
fn a_recommendation_fits_the_computer() -> Outcome {
    let mut heavy = image("debian", "13", "x86_64", 'a');
    heavy["ram_mb"] = json!(8192);
    let mut dead = image("void", "1", "x86_64", 'd');
    dead["status"] = json!("stale");
    let known = catalog(&[
        heavy,
        image("fedora", "44", "x86_64", 'b'),
        image("mint", "22", "x86_64", 'c'),
        dead,
    ])?;
    let mut wish = Wish {
        usage: "office".to_owned(),
        arch: "x86_64".to_owned(),
        memory_gb: Some(4),
        first_time: true,
    };
    let names = |wish: &Wish| -> Vec<String> {
        known
            .recommend(wish, 3)
            .iter()
            .map(|i| i.family.clone())
            .collect()
    };
    assert_eq!(names(&wish), ["mint", "fedora"]);
    wish.memory_gb = None;
    wish.first_time = false;
    assert_eq!(names(&wish), ["debian", "fedora", "mint"]);
    wish.arch = "riscv64".to_owned();
    assert!(names(&wish).is_empty());
    Ok(())
}

#[test]
fn a_version_wins_over_the_same_digits_elsewhere() -> Outcome {
    let known = catalog(&[
        image("debian", "13", "x86_64", 'a'),
        image("debian", "4", "aarch64", 'b'),
    ])?;
    assert_eq!(known.search("debian 4", 1)[0].version, "4");
    Ok(())
}

#[test]
fn an_image_without_a_desktop_is_for_servers() -> Outcome {
    let mut bare = image("ubuntu", "26.04", "x86_64", 'a');
    bare["desktop"] = json!("none");
    bare["id"] = json!("bare");
    let known = catalog(&[bare.clone(), image("mint", "22", "x86_64", 'b')])?;
    let mut wish = Wish {
        usage: "office".to_owned(),
        arch: "x86_64".to_owned(),
        memory_gb: None,
        first_time: false,
    };
    let mut tuned = image("mint", "22", "x86_64", 'c');
    tuned["edition"] = json!("amd64v3");
    let mut plain = image("mint", "22", "x86_64", 'd');
    plain["ram_mb"] = json!(6144);
    let heavy = catalog(&[tuned, plain])?;
    wish.memory_gb = Some(4);
    assert!(
        heavy.recommend(&wish, 3).is_empty(),
        "its twin tells the memory"
    );
    let found = known.recommend(&wish, 3);
    assert_eq!(
        found.iter().map(|i| i.family.as_str()).collect::<Vec<_>>(),
        ["mint"]
    );
    wish.usage = "server".to_owned();
    assert!(known.recommend(&wish, 3).is_empty());
    Ok(())
}

#[test]
fn a_file_keeps_the_name_its_address_does_not_give() -> Outcome {
    let mut shared = image("glf-os", "1", "x86_64", 'a');
    shared["url"] = json!("https://example.org/files/689/download");
    shared["file_name"] = json!("GLF-OS.iso");
    let known = catalog(&[shared])?;
    let read = sums(&format!("{}  GLF-OS.iso", hash('b')));
    let verdict = known.verify(&read[0], &[]);
    assert_eq!(verdict, Verdict::Different(&known.images()[0]));
    Ok(())
}
