//! The screens the user turned off, and what Nox keeps of them between launches.

/// As many screens as Nox remembers. The oldest one gives way.
pub const MOST: usize = 32;
/// The longest list `write` gives: 32 digits a screen, a comma between two.
pub const LONGEST: usize = MOST * 33 - 1;

/// One attached screen. macOS may give `number` to another screen later, while
/// `id` follows the same screen. Some screens have no `id`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Display {
    pub number: u32,
    pub id: Option<u128>,
}

#[derive(Debug, Default)]
pub struct Off {
    /// Attached and turned off.
    now: Vec<Display>,
    /// Turned off, attached or not, oldest first. Nothing else is saved.
    kept: Vec<u128>,
}

impl Off {
    /// Anyone can edit the saved list: what is not an id is left out.
    pub fn read(text: &str) -> Self {
        let mut off = Self::default();
        if text.len() <= LONGEST {
            for id in text.split(',').filter_map(id) {
                if !off.kept.contains(&id) {
                    off.kept.push(id)
                }
            }
        }
        off
    }
    pub fn write(&self) -> String {
        let ids: Vec<_> = self.kept.iter().map(|id| format!("{id:032x}")).collect();
        ids.join(",")
    }
    /// Follows the attached screens. Call it before `hides` when they change.
    pub fn settle(&mut self, all: &[Display]) {
        self.now.retain(|d| all.contains(d));
        // An id shared by two screens could hide the wrong one: forget it.
        self.kept
            .retain(|id| all.iter().filter(|d| d.id == Some(*id)).count() < 2);
        for d in all {
            if d.id.is_some_and(|id| self.kept.contains(&id)) && !self.now.contains(d) {
                self.now.push(*d)
            }
        }
    }
    /// The user turns an attached screen off, or on again.
    pub fn set(&mut self, number: u32, off: bool, all: &[Display]) {
        let Some(d) = all.iter().find(|d| d.number == number) else {
            return;
        };
        self.now.retain(|n| n != d);
        self.kept.retain(|id| Some(*id) != d.id);
        if off {
            self.now.push(*d);
            self.kept.extend(d.id);
        }
        self.settle(all);
        if self.kept.len() > MOST {
            self.kept.remove(0);
        }
    }
    pub fn hides(&self, number: u32) -> bool {
        self.now.iter().any(|d| d.number == number)
    }
}

fn id(text: &str) -> Option<u128> {
    let digits = text.len() == 32 && text.bytes().all(|b| b.is_ascii_hexdigit());
    let id = u128::from_str_radix(text, 16).ok()?;
    (digits && id != 0).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAC: Display = screen(1, 0xA);
    const DESK: Display = screen(2, 0xB);

    const fn screen(number: u32, id: u128) -> Display {
        Display {
            number,
            id: Some(id),
        }
    }
    fn shown(off: &Off, all: &[Display]) -> Vec<u32> {
        let numbers = all.iter().map(|d| d.number);
        numbers.filter(|n| !off.hides(*n)).collect()
    }
    /// Nox quits, then opens with these screens.
    fn relaunch(off: &Off, all: &[Display]) -> Off {
        let mut next = Off::read(&off.write());
        next.settle(all);
        next
    }

    #[test]
    fn a_screen_stays_off_after_it_is_unplugged() {
        let mut off = Off::default();
        off.set(2, true, &[MAC, DESK]);
        assert_eq!(shown(&off, &[MAC, DESK]), [1]);
        off.settle(&[MAC]);
        assert_eq!(shown(&off, &[MAC]), [1]);
        // macOS may number it differently the next time.
        let back = [MAC, screen(7, 0xB)];
        off.settle(&back);
        assert_eq!(shown(&off, &back), [1]);
        assert_eq!(shown(&relaunch(&off, &back), &back), [1]);
        // Also when it was away while Nox started.
        let mut late = relaunch(&off, &[MAC]);
        late.settle(&back);
        assert_eq!(shown(&late, &back), [1]);
    }
    #[test]
    fn turning_a_screen_on_again_erases_it() {
        let mut off = Off::default();
        off.set(2, true, &[MAC, DESK]);
        assert_eq!(off.write(), "0000000000000000000000000000000b");
        off.set(2, false, &[MAC, DESK]);
        assert_eq!(off.write(), "");
        assert_eq!(shown(&off, &[MAC, DESK]), [1, 2]);
        off.settle(&[MAC]);
        off.settle(&[MAC, DESK]);
        assert_eq!(shown(&off, &[MAC, DESK]), [1, 2]);
    }
    #[test]
    fn a_reused_number_never_hides_another_screen() {
        let mut off = Off::default();
        off.set(2, true, &[MAC, DESK]);
        // Swapped while the Mac slept: nothing was seen in between.
        let other = [MAC, screen(2, 0xC)];
        off.settle(&other);
        assert_eq!(shown(&off, &other), [1, 2]);
        off.settle(&[MAC, DESK]);
        assert_eq!(shown(&off, &[MAC, DESK]), [1]);
    }
    #[test]
    fn two_screens_of_the_same_model_are_told_apart() {
        let twins = [DESK, screen(3, 0xC)];
        let mut off = Off::default();
        off.set(3, true, &twins);
        assert_eq!(shown(&off, &twins), [2]);
        // Each one has the number of the other after a new start.
        let swapped = [screen(3, 0xB), screen(2, 0xC)];
        assert_eq!(shown(&relaunch(&off, &swapped), &swapped), [3]);
    }
    #[test]
    fn an_id_shared_by_two_screens_counts_for_none() {
        let twins = [DESK, screen(3, 0xB)];
        let mut off = Off::default();
        off.set(3, true, &twins);
        assert_eq!(shown(&off, &twins), [2]);
        assert_eq!(off.write(), "");
        assert_eq!(shown(&relaunch(&off, &twins), &twins), [2, 3]);
        off.settle(&[DESK]);
        assert_eq!(shown(&off, &[DESK]), [2]);
        // The second one arrives later: the first stays off, for this session.
        let mut off = Off::default();
        off.set(2, true, &[DESK]);
        off.settle(&twins);
        assert_eq!(shown(&off, &twins), [3]);
        off.settle(&twins[1..]);
        assert_eq!(shown(&off, &twins[1..]), [3]);
    }
    #[test]
    fn a_screen_without_an_id_is_off_until_it_leaves() {
        let bare = Display {
            number: 4,
            id: None,
        };
        let mut off = Off::default();
        off.set(4, true, &[MAC, bare]);
        off.settle(&[MAC, bare]);
        assert_eq!(shown(&off, &[MAC, bare]), [1]);
        assert_eq!(off.write(), "");
        off.settle(&[MAC]);
        off.settle(&[MAC, bare]);
        assert_eq!(shown(&off, &[MAC, bare]), [1, 4]);
    }
    #[test]
    fn a_damaged_list_is_left_out() {
        let good = "0000000000000000000000000000000b";
        for bad in [
            "",
            ",",
            "b",
            "é",
            "00000000000000000000000000000000",
            "+000000000000000000000000000000b",
            "-000000000000000000000000000000b",
            "0000000000000000000000000000000g",
            " 000000000000000000000000000000b",
            "00000000000000000000000000000000b",
            "00000000-0000-0000-0000-00000000000b",
            "000000000000000000000000000000é",
        ] {
            assert_eq!(Off::read(bad).write(), "", "{bad}");
            assert_eq!(Off::read(&format!("{bad},{good},{bad}")).write(), good);
        }
        assert_eq!(Off::read(&format!("{good},{good}")).write(), good);
        assert_eq!(Off::read(&good.to_uppercase()).write(), good);
        // Far too long: none of it is trusted.
        assert_eq!(Off::read(&format!("{good},").repeat(MOST + 1)).write(), "");
    }
    #[test]
    fn a_full_list_drops_the_oldest() {
        let mut off = Off::default();
        for n in 1..=MOST as u32 {
            off.set(n, true, &[screen(n, n.into())]);
        }
        let full = off.write();
        assert_eq!(full.len(), LONGEST);
        assert_eq!(Off::read(&full).write(), full);
        // A shared id is not kept, so it takes the place of none.
        off.set(98, true, &[screen(98, 98), screen(97, 98)]);
        assert_eq!(off.write(), full);
        let last = screen(99, 99);
        off.set(99, true, &[last]);
        assert_eq!(off.write().len(), LONGEST);
        assert_eq!(shown(&relaunch(&off, &[last]), &[last]), []);
        let first = [screen(1, 1), screen(2, 2)];
        assert_eq!(shown(&relaunch(&off, &first), &first), [1]);
    }
    #[test]
    fn every_screen_can_be_off() {
        let all = [MAC, DESK];
        let mut off = Off::default();
        off.set(1, true, &all);
        off.set(2, true, &all);
        assert_eq!(shown(&off, &all), []);
        let mut off = relaunch(&off, &all);
        assert_eq!(shown(&off, &all), []);
        off.set(1, false, &all);
        assert_eq!(shown(&relaunch(&off, &all), &all), [1]);
        // A click that comes after the screen left does nothing.
        off.set(2, false, &[MAC]);
        assert_eq!(shown(&relaunch(&off, &all), &all), [1]);
    }
}
