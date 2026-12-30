// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::error::Error;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

type Checked = Result<(), Box<dyn Error>>;

const PROGRAM: &str = env!("CARGO_BIN_EXE_bonk-discord");
const EXAMPLE: &str = include_str!("../../../deploy/config.example.toml");
const AVAILABILITY: &str = include_str!("../../../.github/workflows/availability.yml");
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

    fn program(&self, command: &str) -> Command {
        let mut program = Command::new(PROGRAM);
        program
            .arg(command)
            .arg("--config")
            .arg(self.folder.join("config.toml"))
            .env("CREDENTIALS_DIRECTORY", self.folder.join("credentials"));
        program
    }

    fn run(&self, command: &str) -> std::io::Result<Output> {
        self.program(command).output()
    }

    fn unpack(&self) -> std::io::Result<PathBuf> {
        let tree = self.folder.join("tree");
        fs::create_dir_all(tree.join("usr/lib"))?;
        fs::create_dir_all(tree.join("usr/share"))?;
        fs::rename(
            self.folder.join("programs"),
            tree.join("usr/lib/bonk-discord"),
        )?;
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        symlink(data.canonicalize()?, tree.join("usr/share/bonk-discord"))?;
        Ok(tree)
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
    assert!(error(&site.run("check")?).contains("site: http://x is not the root"));
    for wrong in ["http://x", "https://x/", ""] {
        let address = Host::prepare("address", |config| {
            config.replace("https://bot.bonk-os.app", wrong)
        })?;
        let expected = format!("address: {wrong} is not the root of an HTTPS site");
        assert!(error(&address.run("check")?).contains(&expected), "{wrong}");
    }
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
fn the_configuration_of_the_version_with_pages_is_still_read() -> Checked {
    let host = Host::prepare("with-pages", |config| {
        config.replace("\n[discord]", "indexed = true\n\n[discord]")
    })?;
    let output = host.run("check")?;
    assert!(output.status.success(), "{}", error(&output));
    assert!(error(&output).contains("key=indexed"), "{}", error(&output));
    Ok(())
}

#[test]
fn a_bot_without_an_address_of_its_own_says_so_and_works() -> Checked {
    const WARNING: &str = "discord.address is not set";
    let host = Host::prepare("own-address", |config| config)?;
    assert!(!error(&host.run("serve")?).contains(WARNING));
    let alone = Host::prepare("no-own-address", |config| {
        config.replace("address = \"https://bot.bonk-os.app\"\n", "")
    })?;
    assert!(error(&alone.run("serve")?).contains(WARNING));
    let output = alone.run("check")?;
    assert!(output.status.success(), "{}", error(&output));
    Ok(())
}

#[test]
fn an_unpacked_package_is_rehearsed_under_the_configuration_in_place() -> Checked {
    let host = Host::prepare("tree", |config| config)?;
    let tree = host.unpack()?;
    fs::remove_dir(host.folder.join("state"))?;
    fs::remove_dir(host.folder.join("runtime"))?;
    assert!(!host.run("check")?.status.success());
    let scratch = host.folder.join("scratch");
    fs::create_dir(&scratch)?;
    let mut rehearsal = host.program("check");
    rehearsal.arg("--tree").arg(tree);
    rehearsal.arg("--scratch").arg(&scratch);
    let output = rehearsal.output()?;
    assert!(output.status.success(), "{}", error(&output));
    assert!(fs::read_dir(&scratch)?.next().is_some());
    Ok(())
}

#[test]
fn the_addresses_to_check_come_from_any_valid_configuration() -> Checked {
    let host = Host::prepare("addresses", |config| {
        config
            .replace("listen = \"127.0.0.1:8787\"", "listen='127.0.0.1:81' # ip")
            .replace("site = \"", "site   =   \"")
    })?;
    let output = host.run("addresses")?;
    assert!(output.status.success(), "{}", error(&output));
    assert_eq!(
        String::from_utf8(output.stdout)?,
        "local http://127.0.0.1:81/ping\npublic https://bot.bonk-os.app/ping\n"
    );
    let alone = Host::prepare("one-address", |config| {
        config.replace("address = \"https://bot.bonk-os.app\"\n", "")
    })?;
    assert_eq!(
        String::from_utf8(alone.run("addresses")?.stdout)?,
        "local http://127.0.0.1:8787/ping\npublic https://discord.bonk-os.app/ping\n"
    );
    let broken = Host::prepare("no-address", |config| config.replace("listen", "other"))?;
    let output = broken.run("addresses")?;
    assert!(!output.status.success() && output.stdout.is_empty());
    assert!(error(&output).contains("listen"), "{}", error(&output));
    Ok(())
}

#[test]
fn the_watch_outside_the_host_asks_the_address_of_the_bot() -> Checked {
    let host = Host::prepare("outside", |config| config)?;
    let known = String::from_utf8(host.run("addresses")?.stdout)?;
    let public = known.lines().find_map(|line| line.strip_prefix("public "));
    let mut lines = AVAILABILITY.lines().map(str::trim);
    let asked = lines.find_map(|line| line.strip_prefix("ADDRESS: "));
    assert_eq!(asked, Some("https://bot.bonk-os.app/ping"));
    assert_eq!(asked, public);
    Ok(())
}

#[test]
fn the_watch_outside_the_host_accepts_only_200_without_a_redirection() -> Checked {
    const STAND_INS: &str = r#"
sleep() { :; }
curl() {
  for option; do
    case $option in
      --location* | --follow | -L* | -[!-]*L*) echo 200; return ;;
    esac
  done
  echo "$ANSWER"
}
"#;
    let (_, script) = AVAILABILITY
        .split_once("run: |\n")
        .ok_or("the watch runs no script")?;
    for (answer, accepted) in [
        ("200", true),
        ("000", false),
        ("204", false),
        ("301", false),
        ("308", false),
        ("404", false),
        ("503", false),
    ] {
        let output = Command::new("bash")
            .args(["-ec", &format!("{STAND_INS}{script}")])
            .env("ANSWER", answer)
            .env("ADDRESS", "https://bot.example.org/ping")
            .output()?;
        assert_eq!(
            output.status.success(),
            accepted,
            "{answer}: {}",
            error(&output)
        );
    }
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
    for arguments in [
        &[][..],
        &["dance"][..],
        &["check", "--file", "x"][..],
        &["check", "--tree"][..],
        &["serve", "--tree", "/"][..],
        &["addresses", "--scratch", "/tmp"][..],
    ] {
        let output = Command::new(PROGRAM).args(arguments).output()?;
        assert!(error(&output).contains("Usage:") || error(&output).contains("config.toml"));
        assert!(!output.status.success());
    }
    Ok(())
}
