// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::Deserialize;

use super::Read;

const SECTOR: u64 = 512;
const SWAPS: &str = "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LinuxFacts {
    linux_disks: Vec<LinuxDisk>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LinuxDisk {
    name: String,
    attached: String,
    size_bytes: u64,
    model: String,
    #[serde(default)]
    vendor: Option<String>,
    #[serde(default)]
    card: Option<String>,
    id: String,
    serial: String,
    #[serde(default)]
    removable: bool,
    #[serde(default)]
    partitions: Vec<LinuxPartition>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LinuxPartition {
    name: String,
    size_bytes: u64,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    fs: Option<String>,
    #[serde(default)]
    table_type: Option<String>,
    #[serde(default)]
    mount: Option<String>,
    #[serde(default)]
    holders: Vec<String>,
}

#[derive(Default)]
struct Tree {
    reads: Vec<Read>,
    mounts: String,
    swaps: String,
    names: Vec<String>,
}

pub(super) fn reads(facts: &LinuxFacts) -> Vec<Read> {
    let mut tree = Tree {
        swaps: SWAPS.to_owned(),
        ..Tree::default()
    };
    for (index, disk) in facts.linux_disks.iter().enumerate() {
        tree.disk(index, disk);
    }
    let names = tree.names.join("\n");
    tree.reads.push(Read::new("dir", "/sys/block", names));
    tree.reads
        .push(Read::new("file", "/proc/self/mountinfo", tree.mounts));
    tree.reads
        .push(Read::new("file", "/proc/swaps", tree.swaps));
    tree.reads
}

impl Tree {
    fn file(&mut self, path: String, content: impl std::fmt::Display) {
        self.reads
            .push(Read::new("file", path, format!("{content}\n")));
    }

    fn disk(&mut self, index: usize, disk: &LinuxDisk) {
        let base = format!("/sys/block/{}", disk.name);
        let number = format!("{}:0", 240 + index);
        self.names.push(disk.name.clone());
        self.reads.push(Read::new(
            "link",
            base.clone(),
            format!("{}/block/{}", disk.attached, disk.name),
        ));
        self.file(format!("{base}/dev"), &number);
        self.file(format!("{base}/size"), disk.size_bytes / SECTOR);
        self.file(format!("{base}/removable"), u8::from(disk.removable));
        self.file(format!("{base}/queue/logical_block_size"), SECTOR);
        self.file(format!("{base}/device/model"), &disk.model);
        if let Some(vendor) = &disk.vendor {
            self.file(format!("{base}/device/vendor"), vendor);
        }
        if let Some(card) = &disk.card {
            self.file(format!("{base}/device/type"), card);
        }
        let link = format!("S:disk/by-id/{}\n", disk.id);
        let serial = BTreeMap::from([("ID_SERIAL_SHORT", disk.serial.as_str())]);
        self.udev(&number, &link, &serial);
        for (position, partition) in disk.partitions.iter().enumerate() {
            self.partition(&base, 240 + index, position + 1, partition);
        }
    }

    fn partition(&mut self, disk: &str, major: usize, number: usize, partition: &LinuxPartition) {
        let base = format!("{disk}/{}", partition.name);
        let devnum = format!("{major}:{number}");
        self.file(format!("{base}/partition"), number);
        self.file(format!("{base}/dev"), &devnum);
        self.file(format!("{base}/size"), partition.size_bytes / SECTOR);
        self.reads.push(Read::new(
            "dir",
            format!("{base}/holders"),
            partition.holders.join("\n"),
        ));
        let known = [
            ("ID_FS_TYPE", &partition.fs),
            ("ID_FS_LABEL", &partition.label),
            ("ID_PART_ENTRY_TYPE", &partition.table_type),
        ];
        let properties = known
            .iter()
            .filter_map(|(key, value)| value.as_deref().map(|value| (*key, value)))
            .collect();
        self.udev(&devnum, "", &properties);
        let fs = partition.fs.as_deref().unwrap_or("none");
        if fs == "swap" {
            let _ = writeln!(self.swaps, "/dev/{} partition 8388604 0 -2", partition.name);
        }
        if let Some(mount) = &partition.mount {
            let _ = writeln!(
                self.mounts,
                "{} 1 {devnum} / {mount} rw - {fs} /dev/{} rw",
                30 + self.mounts.lines().count(),
                partition.name
            );
        }
    }

    fn udev(&mut self, devnum: &str, links: &str, properties: &BTreeMap<&str, &str>) {
        let mut text = links.to_owned();
        for (key, value) in properties {
            let _ = writeln!(text, "E:{key}={value}");
        }
        self.reads
            .push(Read::new("file", format!("/run/udev/data/b{devnum}"), text));
    }
}
