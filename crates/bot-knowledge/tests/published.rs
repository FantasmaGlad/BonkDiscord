// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::path::PathBuf;

use bot_knowledge::{Bonk, Codes, Install, Reference, Report};

type Checked = Result<(), Box<dyn Error>>;

fn bonk() -> Result<Bonk, Box<dyn Error>> {
    let path = std::env::var_os("BONK").ok_or("BONK names no program: see tools.sh")?;
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    Ok(Bonk::new(&PathBuf::from(path), &home))
}

#[tokio::test]
async fn the_codes_come_from_the_program() -> Checked {
    let codes = Codes::read(&bonk()?).await?;
    let code = codes.find("e1003").ok_or("E1003 is missing")?;
    assert_eq!(code.title, "Disk not found");
    assert_eq!(codes.search("not found").next(), Some(code));
    let named = codes.named_in("error [E1003], then E1003 and E3006; not E9999");
    assert_eq!(named.len(), 2);
    Ok(())
}

#[tokio::test]
async fn the_reference_holds_nested_commands() -> Checked {
    let reference = Reference::read(&bonk()?, &["list", "vault"]).await?;
    let page = reference
        .find("vault init")
        .ok_or("vault init is missing")?;
    assert!(page.help.contains("Usage: bonk vault init"));
    assert!(!page.summary.is_empty());
    Ok(())
}

#[test]
fn a_report_is_summarized_without_virtual_disks() -> Checked {
    let text = r#"{"bonk":{"version":"0.1.17"},"system":{"os":"linux","arch":"x86_64","kernel":"6.12"},
        "enumeration":{"ok":true,"error":"unreadable [E1001]","disks":[
        {"path":"/dev/loop0","model":"loop0","size_bytes":1,"bus":"virtual","eligibility":{"verdict":"excluded","reasons":[{"reason":"virtual_disk"}]}},
        {"path":"/dev/sda","model":"Ultra","size_bytes":30752636928,"bus":"usb","eligibility":{"verdict":"offered","warning":"none"}},
        {"path":"/dev/sdb","model":"WD","size_bytes":5,"bus":"sata","eligibility":{"verdict":"excluded","reasons":[{"reason":"system_volume"},{"reason":"system_volume"}]}}]}}"#;
    let report = Report::parse(text)?;
    assert_eq!(report.system, "linux x86_64 6.12");
    assert_eq!((report.disks.len(), report.hidden), (2, 1));
    assert_eq!(report.disks[1].verdict, "excluded: system volume");
    assert!(Report::parse("{}").is_err());
    Ok(())
}

#[test]
fn the_install_guides_are_readable() -> Checked {
    let install = Install::parse(include_str!("../../../data/install.toml"))?;
    assert!(install.guides.len() >= 5);
    assert!(install.guides.iter().all(|g| !g.command.trim().is_empty()));
    Ok(())
}
