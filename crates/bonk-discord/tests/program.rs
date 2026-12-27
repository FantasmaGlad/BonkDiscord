// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

type Checked = Result<(), Box<dyn Error>>;

const PROGRAM: &str = env!("CARGO_BIN_EXE_bonk-discord");
const EXAMPLE: &str = include_str!("../../../deploy/config.example.toml");
const KEY: &str = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

struct Host {
    folder: PathBuf,
}

impl Host {
    fn prepare(name: &str, change: impl Fn(String) -> String) -> Result<Self, Box<dyn Error>> {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("program-{name}"));
        if folder.exists() {
            fs::remove_dir_all(&folder)?;
        }
        for part in ["programs", "state", "runtime", "credentials"] {
            fs::create_dir_all(folder.join(part))?;
        }
        for (variable, name) in [("BONK", "bonk"), ("BOT_RUNNER", "bot-runner")] {
            let program = std::env::var_os(variable)
                .ok_or_else(|| format!("{variable} names no program: see tools.sh"))?;
            fs::copy(program, folder.join("programs").join(name))?;
        }
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let paths = format!(
            "\n[paths]\nprograms = {:?}\ndata = {:?}\nstate = {:?}\nruntime = {:?}\n",
            folder.join("programs"),
            data,
            folder.join("state"),
            folder.join("runtime")
        );
        let known = EXAMPLE
            .replace(&"0".repeat(64), KEY)
            .replace("\"0\"", "\"1\"");
        fs::write(folder.join("config.toml"), change(known) + &paths)?;
        Ok(Self { folder })
    }

    fn run(&self, command: &str) -> std::io::Result<Output> {
        Command::new(PROGRAM)
            .arg(command)
            .arg("--config")
            .arg(self.folder.join("config.toml"))
            .env("CREDENTIALS_DIRECTORY", self.folder.join("credentials"))
            .output()
    }
}

fn error(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_complete_installation_passes_its_rehearsal() -> Checked {
    let host = Host::prepare("complete", |config| config)?;
    let output = host.run("check")?;
    assert!(output.status.success(), "{}", error(&output));
    let shown = String::from_utf8(output.stdout)?;
    assert!(shown.contains("6 machines"), "{shown}");
    Ok(())
}

#[test]
fn a_faulty_installation_fails_its_rehearsal() -> Checked {
    let key = Host::prepare("key", |config| config.replace(KEY, "00"))?;
    assert!(error(&key.run("check")?).contains("64 hexadecimal digits"));
    let machine = Host::prepare("machine", |config| config.replace("linux-laptop", "none"))?;
    assert!(error(&machine.run("check")?).contains("unknown machine: none"));
    let site = Host::prepare("site", |config| {
        config.replace("https://discord.bonk-os.app", "http://x")
    })?;
    assert!(error(&site.run("check")?).contains("not the root of an HTTPS site"));
    let invite = Host::prepare("invite", |config| {
        config.replace("owner =", "invite = \"https://example.org/\"\nowner =")
    })?;
    assert!(error(&invite.run("check")?).contains("not an invitation of Discord"));
    let runner = Host::prepare("runner", |config| config)?;
    fs::write(runner.folder.join("programs/bot-runner"), "not a program")?;
    assert!(!runner.run("check")?.status.success());
    Ok(())
}

#[test]
fn a_key_of_another_version_is_named_and_does_not_stop_the_service() -> Checked {
    let host = Host::prepare("other-version", |config| {
        config.replace("bot_log = \"1\"", "bot_log = \"1\"\nmod_log = \"1\"")
    })?;
    let output = host.run("check")?;
    assert!(output.status.success(), "{}", error(&output));
    assert!(
        error(&output).contains("discord.channels.mod_log"),
        "{}",
        error(&output)
    );
    Ok(())
}

#[test]
fn a_service_without_its_secrets_does_not_start() -> Checked {
    let host = Host::prepare("secrets", |config| {
        config.replace("127.0.0.1:8787", "127.0.0.1:0")
    })?;
    assert!(error(&host.run("serve")?).contains("discord-token"));
    fs::write(host.folder.join("credentials/discord-token"), "\n")?;
    assert!(error(&host.run("serve")?).contains("empty"));
    fs::write(host.folder.join("credentials/discord-token"), "token")?;
    assert!(error(&host.run("serve")?).contains("github-webhook"));
    Ok(())
}

#[test]
fn the_command_line_is_checked() -> Checked {
    let version = Command::new(PROGRAM).arg("--version").output()?;
    let expected = format!("bonk-discord {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(String::from_utf8(version.stdout)?, expected);
    for arguments in [&[][..], &["dance"][..], &["check", "--file", "x"][..]] {
        let output = Command::new(PROGRAM).args(arguments).output()?;
        assert!(error(&output).contains("Usage:") || error(&output).contains("config.toml"));
        assert!(!output.status.success());
    }
    Ok(())
}
