//! Earphone levels read from the text report of the system Bluetooth profiler.
//! The report is untrusted: unknown shapes are skipped, never an error.
use crate::scene::{Icon, MINT, PEACH, Stat};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pods {
    pub name: String,
    pub product: u16,
    pub apple: bool,
    pub left: Option<u8>,
    pub right: Option<u8>,
    pub case: Option<u8>,
    /// Single level of headphones without separate sides.
    pub main: Option<u8>,
}
impl Pods {
    pub fn icon(&self) -> Icon {
        match (self.apple, self.product) {
            (true, 0x2002 | 0x200F) => Icon::Pods,
            (true, 0x200A | 0x201F) => Icon::Max,
            (true, 0x200E | 0x2013 | 0x2014 | 0x2019 | 0x201B | 0x2024 | 0x2027) => Icon::Buds,
            _ if self.left.or(self.right).is_some() => Icon::Buds,
            _ => Icon::Headphones,
        }
    }
    pub fn levels(&self) -> Vec<Stat> {
        let sides = [("L", self.left), ("R", self.right), ("CASE", self.case)];
        let mut all: Vec<_> = sides.to_vec();
        if self.left.or(self.right).is_none() {
            all.insert(0, ("BATTERY", self.main));
        }
        all.into_iter()
            .filter_map(|(label, level)| {
                let level = level?.min(100);
                Some(Stat {
                    icon: self.icon(),
                    label,
                    value: format!("{level}%"),
                    other: None,
                    ratio: f64::from(level) / 100.,
                    color: if level <= 20 { PEACH } else { MINT },
                })
            })
            .collect()
    }
    /// One ring for the Today card.
    pub fn summary(&self) -> Option<Stat> {
        let level = self.lowest()?;
        self.levels()
            .into_iter()
            .find(|s| s.value == format!("{level}%"))
    }
    /// The lowest level in the ears decides when to charge. The case does not count.
    pub fn lowest(&self) -> Option<u8> {
        [self.left, self.right, self.main]
            .into_iter()
            .flatten()
            .min()
    }
    fn set(&mut self, key: &str, value: &str) {
        let level = || {
            let digits = value.trim().trim_end_matches('%').trim_end();
            digits.parse::<u8>().ok().filter(|v| *v <= 100)
        };
        let id = || {
            let raw = value.split_whitespace().next()?;
            u16::from_str_radix(raw.strip_prefix("0x").unwrap_or(raw), 16).ok()
        };
        match key {
            "device_batteryLevelLeft" => self.left = level(),
            "device_batteryLevelRight" => self.right = level(),
            "device_batteryLevelCase" => self.case = level(),
            "device_batteryLevelMain" | "device_batteryLevel" => self.main = level(),
            "device_productID" => self.product = id().unwrap_or(0),
            "device_vendorID" => self.apple = id() == Some(0x004C),
            _ => {}
        }
    }
}

/// Connected devices that report at least one level, in report order.
pub fn connected(report: &str) -> Vec<Pods> {
    let mut found: Vec<Pods> = Vec::new();
    // Names of the enclosing objects. An array repeats the name that holds it.
    let mut path: Vec<String> = Vec::new();
    let mut key: Option<String> = None;
    let mut last: Option<String> = None;
    let mut chars = report.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let Some(text) = string(&mut chars) else {
                    break;
                };
                let Some(key) = key.take() else {
                    last = Some(text);
                    continue;
                };
                if let [.., list, name] = path.as_slice()
                    && list == "device_connected"
                {
                    if found.last().is_none_or(|p| p.name != *name) {
                        found.push(Pods {
                            name: name.clone(),
                            ..Pods::default()
                        })
                    }
                    if let Some(p) = found.last_mut() {
                        p.set(&key, &text)
                    }
                }
            }
            ':' => key = last.take(),
            '{' | '[' => {
                if path.len() == 32 {
                    break;
                }
                // Objects inside a list add no name of their own.
                let name = key.take().or_else(|| path.last().cloned());
                path.push(name.unwrap_or_default());
            }
            '}' | ']' => {
                path.pop();
                key = None;
            }
            ',' => {
                key = None;
                last = None;
            }
            _ => {}
        }
    }
    found.retain(|p| !p.levels().is_empty());
    for p in &mut found {
        p.name = p
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect();
    }
    found
}
fn string(chars: &mut std::str::Chars) -> Option<String> {
    let mut out = String::new();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'u' => {
                    let mut code = 0;
                    for _ in 0..4 {
                        code = code * 16 + chars.next()?.to_digit(16)?;
                    }
                    out.push(char::from_u32(code).unwrap_or('\u{FFFD}'))
                }
                'n' | 't' | 'r' | 'b' | 'f' => out.push(' '),
                other => out.push(other),
            },
            other => out.push(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Shape of a report on macOS, with invented devices.
    const REPORT: &str = r#"{
  "SPBluetoothDataType" : [
    {
      "controller_properties" : { "controller_state" : "attrib_on", "controller_vendorID" : "0x004C (Apple)" },
      "device_connected" : [
        {
          "Keyboard" : { "device_minorType" : "Keyboard", "device_services" : "0x400000 < BLE, HID >" }
        },
        {
          "Alex\u2019s \"AirPods\" Pro" : {
            "device_address" : "00:11:22:33:44:55",
            "device_batteryLevelCase" : "64%",
            "device_batteryLevelLeft" : "82%",
            "device_batteryLevelRight" : "9%",
            "device_productID" : "0x2024",
            "device_vendorID" : "0x004C"
          }
        },
        {
          "Studio" : { "device_batteryLevelMain" : "55%", "device_productID" : "0x0001", "device_vendorID" : "0x1234" }
        }
      ],
      "device_not_connected" : [
        { "Old Pods" : { "device_batteryLevelLeft" : "40%", "device_vendorID" : "0x004C" } }
      ]
    }
  ]
}"#;
    #[test]
    fn reads_every_level_of_connected_devices_only() {
        let all = connected(REPORT);
        assert_eq!(all.len(), 2);
        let p = &all[0];
        assert_eq!(p.name, "Alex’s \"AirPods\" Pro");
        assert_eq!((p.left, p.right, p.case), (Some(82), Some(9), Some(64)));
        assert_eq!((p.icon(), p.lowest()), (Icon::Buds, Some(9)));
        let labels: Vec<_> = p.levels().iter().map(|s| (s.label, s.color)).collect();
        assert_eq!(labels, [("L", MINT), ("R", PEACH), ("CASE", MINT)]);
        assert_eq!(all[1].icon(), Icon::Headphones);
        assert_eq!(all[1].levels()[0].label, "BATTERY");
    }
    #[test]
    fn broken_reports_never_panic_or_invent_levels() {
        for end in (0..REPORT.len()).filter(|i| REPORT.is_char_boundary(*i)) {
            connected(&REPORT[..end]);
        }
        for bad in ["", "[]", "{\"a\":", "\"\\u12", "]]]}}}", &"[".repeat(5000)] {
            assert!(connected(bad).is_empty());
        }
        let odd = REPORT.replace("82%", "820%").replace("64%", "n/a");
        let p = &connected(&odd)[0];
        assert_eq!((p.left, p.case), (None, None));
    }
    #[test]
    fn one_missing_side_still_shows_the_other() {
        let p = Pods {
            right: Some(50),
            main: Some(50),
            ..Pods::default()
        };
        assert_eq!(p.levels().len(), 1);
        assert_eq!(p.levels()[0].label, "R");
    }
}
