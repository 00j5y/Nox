//! Native readings normalized before delivery to the activity queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Audio {
    pub id: u32,
    pub name: String,
    pub volume: Option<u8>,
    pub muted: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Power {
    pub percent: u8,
    pub ac: bool,
    pub charging: bool,
}
pub type Signal = (String, String, f64);
impl Power {
    pub fn from_counts(current: i64, max: i64, ac: bool, charging: bool) -> Option<Self> {
        if max <= 0 || !(0..=max).contains(&current) {
            return None;
        }
        Some(Self {
            percent: (100. * current as f64 / max as f64).round() as u8,
            ac,
            charging: ac && charging,
        })
    }
    pub fn label(self) -> String {
        format!(
            "{}% · {}",
            self.percent,
            if self.charging {
                "Charging"
            } else if self.ac {
                "Plugged in"
            } else {
                "Battery"
            }
        )
    }
    pub fn change(self, old: Self) -> Option<Signal> {
        let low = !self.ac
            && [20, 10, 5]
                .iter()
                .any(|&v| self.percent <= v && (old.percent > v || old.ac));
        if !low && (self.ac, self.charging) == (old.ac, old.charging) {
            return None;
        }
        Some((
            if low { "Low battery" } else { "Power" }.into(),
            self.label(),
            self.percent as f64 / 100.,
        ))
    }
}
impl Audio {
    pub fn change(&self, old: &Self) -> Option<Signal> {
        if old == self {
            return None;
        }
        let title = if self.id != old.id {
            "Audio output".into()
        } else if self.muted {
            "Muted".into()
        } else if let Some(v) = self.volume {
            format!("Volume  {v}%")
        } else {
            "Output active".into()
        };
        Some((
            title,
            self.name.clone(),
            if self.muted {
                0.
            } else {
                self.volume.unwrap_or(0) as f64 / 100.
            },
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_storm_on_power_updates() {
        let p = |v, ac| Power::from_counts(v, 200, ac, ac).unwrap();
        assert_eq!(p(40, false).percent, 20);
        assert!(p(40, false).change(p(42, false)).is_some());
        assert!(p(38, false).change(p(40, false)).is_none());
        assert!(p(36, true).change(p(38, false)).is_some());
        assert!(Power::from_counts(40, 0, true, true).is_none());
    }
    #[test]
    fn mute_and_route_take_priority() {
        let mut a = Audio {
            id: 1,
            name: "Output".into(),
            volume: Some(80),
            muted: false,
        };
        let b = a.clone();
        assert!(a.change(&b).is_none());
        a.muted = true;
        assert_eq!(a.change(&b).unwrap().2, 0.);
        a.id = 2;
        assert_eq!(a.change(&b).unwrap().0, "Audio output");
    }
}

/// Only report changes observed in Core Audio. No inference about pairing.
pub fn bluetooth_change(old: &[(u32, String)], current: &[(u32, String)]) -> Option<Signal> {
    for (from, to, label, value) in [
        (old, current, "Bluetooth audio available", 1.),
        (current, old, "Bluetooth audio removed", 0.),
    ] {
        if let Some((_, name)) = to.iter().find(|(id, _)| !from.iter().any(|(i, _)| id == i)) {
            return Some((label.into(), name.clone(), value));
        }
    }
    None
}
#[test]
fn audio_accessories_are_keyed_by_device_id() {
    let a = (100, "Pods".into());
    let b = (101, "Pods".into());
    let all = [a.clone(), b.clone()];
    assert_eq!(bluetooth_change(&all, &[b, a.clone()]), None);
    let one = std::slice::from_ref(&a);
    assert_eq!(bluetooth_change(one, &all).unwrap().2, 1.);
    assert_eq!(bluetooth_change(&all, one).unwrap().2, 0.);
}
