//! Optional machine-local progress reports. Bounded by category, no free text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Job {
    pub kind: usize,
    pub percent: u8,
    pub expires: u64,
}
pub const KINDS: [(&str, &str); 6] = [
    ("download", "Download"),
    ("transfer", "File transfer"),
    ("build", "Build"),
    ("agent", "Coding assistant"),
    ("brightness", "Brightness"),
    ("keyboard", "Keyboard light"),
];
impl Job {
    pub fn parse(raw: &str, now: u64) -> Option<Self> {
        if raw.len() > 18 {
            return None;
        }
        let (key, number) = raw.split_once(' ')?;
        let kind = KINDS.iter().position(|&(k, _)| k == key)?;
        if number.is_empty() || number.len() > 3 || !number.bytes().all(|v| v.is_ascii_digit()) {
            return None;
        }
        let percent = number.parse::<u8>().ok().filter(|v| *v <= 100)?;
        let expires = now.saturating_add(if kind >= 4 {
            1300
        } else if percent == 100 {
            2600
        } else {
            120_000
        });
        Some(Self {
            kind,
            percent,
            expires,
        })
    }
    pub fn title(self) -> &'static str {
        KINDS[self.kind].1
    }
    pub fn ratio(self) -> f64 {
        self.percent as f64 / 100.
    }
}
#[derive(Default, Debug)]
pub struct Jobs([Option<Job>; 4]);
impl Jobs {
    pub fn update(&mut self, job: Job) {
        if let Some(slot) = self.0.get_mut(job.kind) {
            *slot = Some(job)
        }
    }
    pub fn visible(&self, now: u64) -> Option<Job> {
        self.0
            .iter()
            .flatten()
            .copied()
            .filter(|j| j.expires > now)
            .max_by_key(|j| (j.percent == 100, j.expires))
    }
    pub fn deadline(&self, now: u64) -> Option<u64> {
        self.0
            .iter()
            .flatten()
            .map(|j| j.expires)
            .filter(|e| *e > now)
            .min()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds() {
        for input in [
            "transfer 101",
            "agent 12%",
            "build -4",
            "eval 10",
            "agent 2 more",
            "keyboard ",
            "brightness 256",
            "download 1\n",
        ] {
            assert!(Job::parse(input, 0).is_none())
        }
        assert_eq!(Job::parse("keyboard 0", 2).unwrap().expires, 1302)
    }
    #[test]
    fn finish_and_resume() {
        let mut jobs = Jobs::default();
        for (i, s) in ["build 1", "download 70", "build 100", "brightness 35"]
            .iter()
            .enumerate()
        {
            jobs.update(Job::parse(s, i as u64).unwrap());
        }
        assert_eq!(jobs.visible(10).unwrap().title(), "Build");
        assert_eq!(jobs.deadline(10), Some(2602));
        assert_eq!(jobs.visible(2602).unwrap().title(), "Download");
        assert!(jobs.visible(120001).is_none());
        assert_eq!(jobs.deadline(120001), None)
    }
}
