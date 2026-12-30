// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 FantasmaGlad

use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
pub(crate) struct Turn {
    #[serde(default)]
    pub(crate) page: Option<usize>,
}

pub(crate) struct Pager {
    pub(crate) number: usize,
    pub(crate) pages: usize,
    size: usize,
}

impl Pager {
    pub(crate) fn new(turn: &Turn, items: usize, size: usize) -> Option<Self> {
        let pages = items.div_ceil(size).max(1);
        let number = turn.page.unwrap_or(1);
        (1..=pages).contains(&number).then_some(Self {
            number,
            pages,
            size,
        })
    }

    pub(crate) fn cut<'a, T>(&self, items: &'a [T]) -> &'a [T] {
        let start = ((self.number - 1) * self.size).min(items.len());
        let end = (start + self.size).min(items.len());
        &items[start..end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_cover_every_item_once() -> Result<(), &'static str> {
        let items: Vec<u8> = (0..7).collect();
        let at = |page| Pager::new(&Turn { page }, items.len(), 3);
        let shown = |page| at(page).map(|pager| pager.cut(&items).to_vec());
        assert_eq!(shown(None), Some(vec![0, 1, 2]));
        assert_eq!(shown(Some(2)), Some(vec![3, 4, 5]));
        assert_eq!(shown(Some(3)), Some(vec![6]));
        assert_eq!(at(Some(3)).ok_or("no page")?.pages, 3);
        assert!(at(Some(4)).is_none() && at(Some(0)).is_none());
        assert!(Pager::new(&Turn::default(), 0, 3).is_some());
        Ok(())
    }
}
