//! Strict envelope grammar shared by the optional, offline verification paths.
//! Syntax alone never grants a license or authorizes installation.
pub fn unhex(input: &str, bytes: usize) -> Option<Vec<u8>> {
    if input.len() != bytes.checked_mul(2)?
        || !input
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        return None;
    }
    (0..input.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&input[i..i + 2], 16).ok())
        .collect()
}
pub fn envelope(raw: &str) -> Option<(&str, Vec<u8>)> {
    if raw.len() > 320 {
        return None;
    }
    let (msg, signature) = raw.strip_suffix('\n').unwrap_or(raw).split_once('\n')?;
    if !(16..=144).contains(&signature.len()) {
        return None;
    }
    Some((msg, unhex(signature, signature.len() / 2)?))
}
pub fn license(msg: &str) -> bool {
    msg.strip_prefix("nox-license-v1 perpetual ")
        .and_then(|id| unhex(id, 16))
        .is_some()
}
pub fn digest(msg: &str, current: u64) -> Option<&str> {
    let (build, sha) = msg.strip_prefix("nox-dmg-arm64-v1 ")?.split_once(' ')?;
    let next = build.parse::<u64>().ok()?;
    if next <= current || build != next.to_string() {
        return None;
    }
    unhex(sha, 32)?;
    Some(sha)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn format_checks() {
        let msg = format!("nox-license-v1 perpetual {}", "a1".repeat(16));
        assert!(license(&msg));
        assert!(!license(&(msg.clone() + " ")));
        let record = format!("{msg}\n{}", "ab".repeat(70));
        assert_eq!(envelope(&record).unwrap().0, msg);
        for bad in [
            "",
            "\nff",
            "hello\nabcdefghijklmno0",
            "abc\n00000000000000000",
            "abc\n🤔🤔🤔🤔",
        ] {
            assert!(envelope(bad).is_none())
        }
        assert!(envelope(&(record + "\n\n")).is_none());
    }
    #[test]
    fn require_newer_arm_release() {
        let hash = "c1".repeat(32);
        for build in ["0", "9", "10", "011", "+11", "11 ", "18446744073709551616"] {
            assert!(digest(&format!("nox-dmg-arm64-v1 {build} {hash}"), 10).is_none());
        }
        let msg = format!("nox-dmg-arm64-v1 11 {hash}");
        assert_eq!(digest(&msg, 10), Some(hash.as_str()));
        assert!(!license(&msg));
        assert!(digest(&msg.replace("arm64", "x86"), 10).is_none());
    }
}
