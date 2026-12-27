// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::program::ReadError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edition {
    Window,
    CommandLine,
}

impl Edition {
    pub const ALL: [(Self, &'static str, &'static str); 2] = [
        (Self::Window, "gui", "Graphical app and command line"),
        (Self::CommandLine, "cli", "Command line only"),
    ];

    #[must_use]
    pub fn named(id: &str) -> Option<Self> {
        let mut known = Self::ALL.iter();
        known
            .find(|(_, known, _)| *known == id)
            .map(|(edition, ..)| *edition)
    }

    #[must_use]
    pub fn title(self) -> &'static str {
        let mut known = Self::ALL.iter();
        known
            .find(|(edition, ..)| *edition == self)
            .map_or("", |(_, _, title)| title)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    pub id: String,
    pub title: String,
    pub shell: String,
    pub anchor: String,
    #[serde(default)]
    setup: Option<String>,
    #[serde(default)]
    app: Option<String>,
    cli: String,
}

impl Package {
    #[must_use]
    pub fn commands(&self, edition: Edition) -> Option<String> {
        let last = match edition {
            Edition::Window => self.app.as_ref()?,
            Edition::CommandLine => &self.cli,
        };
        Some(match &self.setup {
            Some(setup) => format!("{}\n{last}", setup.trim_end()),
            None => last.clone(),
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Download {
    pub id: String,
    pub title: String,
    pub cpu: String,
    app: BTreeMap<String, String>,
    cli: BTreeMap<String, String>,
}

impl Download {
    fn files(&self, edition: Edition) -> &BTreeMap<String, String> {
        match edition {
            Edition::Window => &self.app,
            Edition::CommandLine => &self.cli,
        }
    }

    #[must_use]
    pub fn file(&self, edition: Edition, cpu: &str, version: &str) -> Option<String> {
        let name = self.files(edition).get(cpu)?;
        Some(name.replace("{version}", version))
    }

    pub fn cpus(&self, edition: Edition) -> impl Iterator<Item = &str> {
        self.files(edition).keys().map(String::as_str)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct PackageFile {
    page: String,
    packages: Vec<Package>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct DownloadFile {
    cpus: BTreeMap<String, String>,
    downloads: Vec<Download>,
}

#[derive(Debug, Clone)]
pub struct Setup {
    pub page: String,
    pub packages: Vec<Package>,
    pub cpus: BTreeMap<String, String>,
    pub downloads: Vec<Download>,
}

impl Setup {
    pub fn parse(packages: &str, downloads: &str) -> Result<Self, ReadError> {
        let packages: PackageFile = toml::from_str(packages).map_err(ReadError::new)?;
        let downloads: DownloadFile = toml::from_str(downloads).map_err(ReadError::new)?;
        for download in &downloads.downloads {
            for (edition, ..) in Edition::ALL {
                if download.file(edition, &download.cpu, "").is_none() {
                    let why = format!("{}: no file for {}", download.id, download.cpu);
                    return Err(ReadError::new(why));
                }
                let unknown = download
                    .cpus(edition)
                    .find(|cpu| !downloads.cpus.contains_key(*cpu));
                if let Some(cpu) = unknown {
                    return Err(ReadError::new(format!(
                        "{}: unknown processor {cpu}",
                        download.id
                    )));
                }
            }
        }
        Ok(Self {
            page: packages.page,
            packages: packages.packages,
            cpus: downloads.cpus,
            downloads: downloads.downloads,
        })
    }

    #[must_use]
    pub fn package(&self, id: &str) -> Option<&Package> {
        self.packages.iter().find(|package| package.id == id)
    }

    #[must_use]
    pub fn download(&self, id: &str) -> Option<&Download> {
        self.downloads.iter().find(|download| download.id == id)
    }
}
