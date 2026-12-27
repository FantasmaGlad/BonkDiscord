// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use std::cmp::Reverse;

use crate::catalog::{Catalog, Family};
use crate::image::Image;

const BEGINNER: &str = "beginner";
const HEADLESS: [&str; 3] = ["server", "homelab", "network"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wish {
    pub usage: String,
    pub arch: String,
    pub memory_gb: Option<u64>,
    pub first_time: bool,
}

impl Wish {
    fn accepts(&self, image: &Image) -> bool {
        image.arch == self.arch
            && image.usb_boot
            && image.is_supported()
            && !image.is_stale()
            && image.download.is_some()
    }

    fn has_its_screen(&self, image: &Image) -> bool {
        let without = matches!(image.desktop.as_deref(), Some("none"));
        without == HEADLESS.contains(&self.usage.as_str())
    }

    fn suits(&self, family: &Family) -> bool {
        family.uses.contains(&self.usage)
    }
}

impl Catalog {
    fn memory(&self, image: &Image) -> Option<u64> {
        let near = |other: &&Image| {
            (&other.family, &other.version, &other.arch, &other.desktop)
                == (&image.family, &image.version, &image.arch, &image.desktop)
        };
        let similar = self.images().iter().filter(near);
        image
            .ram_mb
            .or(similar.filter_map(|other| other.ram_mb).max())
    }

    #[must_use]
    pub fn recommend(&self, wish: &Wish, limit: usize) -> Vec<&Image> {
        let fits = |image: &Image| match (wish.memory_gb, self.memory(image)) {
            (Some(gb), Some(needed)) => needed <= gb * 1024,
            _ => true,
        };
        let suited = self.families().iter().filter(|family| wish.suits(family));
        let mut found: Vec<(bool, &Image)> = suited
            .filter_map(|family| {
                let images = self.images().iter();
                let fit: Vec<&Image> = images
                    .filter(|image| image.family == family.id && wish.accepts(image) && fits(image))
                    .collect();
                let screen = fit.iter().find(|image| wish.has_its_screen(image));
                let other = fit
                    .iter()
                    .find(|image| image.desktop.as_deref() != Some("none"));
                let image = *screen.or(other)?;
                let easy = family.uses.iter().any(|known| known == BEGINNER);
                Some((wish.first_time && easy, image))
            })
            .collect();
        found.sort_by_key(|(easy, _)| Reverse(*easy));
        let images = found.into_iter().map(|(_, image)| image);
        images.take(limit).collect()
    }
}
