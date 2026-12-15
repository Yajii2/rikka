use rikka_compositor_geometry::{Logical, Point, Rect, Size};
use rikka_theme::tab::{CAPTION_GAP, CAPTION_ICON, CLOSE_TARGET, MAX_WIDTH, PADDING, RUN_GAP};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabSlot {
    pub closable: bool,
    pub starts_run: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabRow {
    pub slots: Vec<TabSlot>,
    pub opens: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lane {
    rect: Rect<f64, Logical>,
    tab: f64,
}

impl TabRow {
    pub(crate) fn lane(&self, title: Rect<f64, Logical>, bar: Rect<f64, Logical>) -> Lane {
        let padding = f64::from(PADDING);
        let rect = Rect::new(
            Point::new(title.loc.x, bar.loc.y + padding),
            Size::new(title.size.w, (bar.size.h - padding * 2.0).max(0.0)),
        );
        let seat = if self.opens { rect.size.h } else { 0.0 };
        let gaps = self.runs() as f64 * f64::from(RUN_GAP);
        let room = (rect.size.w - seat - gaps).max(0.0);
        let tab = match self.slots.len() {
            0 => 0.0,
            count => (room / count as f64).min(f64::from(MAX_WIDTH)),
        };
        Lane { rect, tab }
    }

    fn runs(&self) -> usize {
        self.slots
            .iter()
            .skip(1)
            .filter(|slot| slot.starts_run)
            .count()
    }

    fn gap_before(&self, at: f64) -> f64 {
        let crossed: f64 = self
            .slots
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(_, slot)| slot.starts_run)
            .map(|(index, _)| (at - (index as f64 - 1.0)).clamp(0.0, 1.0))
            .sum();
        crossed * f64::from(RUN_GAP)
    }
}

impl Lane {
    pub(crate) fn tab(&self, row: &TabRow, at: f64) -> Rect<f64, Logical> {
        Rect::new(
            Point::new(
                self.rect.loc.x + self.tab * at + row.gap_before(at),
                self.rect.loc.y,
            ),
            Size::new(self.tab, self.rect.size.h),
        )
    }

    pub(crate) fn close(&self, row: &TabRow, index: usize) -> Option<Rect<f64, Logical>> {
        if !row.slots.get(index)?.closable {
            return None;
        }
        let tab = self.tab(row, index as f64);
        let (icon, gap, target) = (
            f64::from(CAPTION_ICON),
            f64::from(CAPTION_GAP),
            f64::from(CLOSE_TARGET),
        );
        if tab.size.w < icon * 2.0 + gap * 3.0 {
            return None;
        }
        Some(Rect::new(
            Point::new(
                tab.loc.x + tab.size.w - gap - icon - target,
                tab.loc.y + (tab.size.h - icon) / 2.0 - target,
            ),
            Size::new(icon + target * 2.0, icon + target * 2.0),
        ))
    }

    pub(crate) fn new_tab(&self, row: &TabRow) -> Option<Rect<f64, Logical>> {
        row.opens.then(|| {
            let after = self.tab(row, row.slots.len() as f64);
            Rect::new(after.loc, Size::new(self.rect.size.h, self.rect.size.h))
        })
    }

    pub(crate) fn index_at(&self, row: &TabRow, at: Point<f64, Logical>) -> Option<usize> {
        (0..row.slots.len()).find(|index| self.tab(row, *index as f64).contains(at))
    }

    pub(crate) fn slot_at(&self, row: &TabRow, x: f64) -> usize {
        (0..=row.slots.len())
            .min_by(|a, b| {
                let distance = |index: usize| (self.tab(row, index as f64).loc.x - x).abs();
                distance(*a).total_cmp(&distance(*b))
            })
            .unwrap_or(0)
    }
}
