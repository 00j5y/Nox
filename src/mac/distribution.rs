//! Optional release diagnostics. No network, server, private keys or installer.
use super::*;
use nox::distribution::{digest, envelope, license, unhex};
use objc2_core_foundation::{CFData, CFDictionary, CFString};
use objc2_security::*;
use std::{io::Read, path::Path, process::Command, ptr::null_mut};

const LICENSE_KEY: Option<&str> = option_env!("NOX_LICENSE_PUBLIC_HEX");
const UPDATE_KEY: Option<&str> = option_env!("NOX_UPDATE_PUBLIC_HEX");

fn verify(public: &[u8], msg: &str, sig: &[u8]) -> bool {
    if public.len() != 65 || public.first() != Some(&4) {
        return false;
    }
    // SAFETY: Security constants are valid CFStrings. Data is retained through
    // both synchronous calls. Never supply a private key or an error pointer.
    unsafe {
        let attrs = CFDictionary::<CFString, CFString>::from_slices(
            &[kSecAttrKeyType, kSecAttrKeyClass],
            &[kSecAttrKeyTypeECSECPrimeRandom, kSecAttrKeyClassPublic],
        );
        let Some(key) =
            SecKey::with_data(&CFData::from_bytes(public), attrs.as_opaque(), null_mut())
        else {
            return false;
        };
        key.verify_signature(
            kSecKeyAlgorithmECDSASignatureMessageX962SHA256,
            &CFData::from_bytes(msg.as_bytes()),
            &CFData::from_bytes(sig),
            null_mut(),
        )
    }
}
fn checked<'a>(public: Option<&str>, raw: &'a str) -> Option<&'a str> {
    let key = unhex(public?, 65)?;
    let (msg, sig) = envelope(raw)?;
    verify(&key, msg, &sig).then_some(msg)
}
fn read(path: &Path) -> Option<String> {
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let mut raw = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(321)
        .read_to_string(&mut raw)
        .ok()?;
    Some(raw)
}
pub(super) fn available() -> bool {
    LICENSE_KEY.and_then(|k| unhex(k, 65)).is_some()
}
fn pref() -> &'static NSString {
    ns_string!("NoxLocalReceiptV1")
}
pub(super) fn status() -> &'static str {
    if !available() {
        return "Developer build · No license required";
    }
    let Some(s) = NSUserDefaults::standardUserDefaults().stringForKey(pref()) else {
        return "No license imported";
    };
    if s.len_utf16() <= 320 && checked(LICENSE_KEY, &s.to_string()).is_some_and(license) {
        "Perpetual license verified offline"
    } else {
        "Invalid receipt"
    }
}
pub(super) fn import(mtm: MainThreadMarker) -> Option<bool> {
    if !available() {
        return Some(false);
    }
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseDirectories(false);
    panel.setCanChooseFiles(true);
    panel.setAllowsMultipleSelection(false);
    panel.setMessage(Some(ns_string!("Select a signed Nox license file.")));
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    let path = panel
        .URL()
        .filter(|url| url.isFileURL())
        .and_then(|url| url.path())
        .map(|p| p.to_string());
    let Some(raw) = path.and_then(|p| read(Path::new(&p))) else {
        return Some(false);
    };
    if !checked(LICENSE_KEY, &raw).is_some_and(license) {
        return Some(false);
    }
    // SAFETY: only a verified ASCII receipt containing an opaque ID and
    // signature is stored. No customer name, email or private key.
    unsafe {
        NSUserDefaults::standardUserDefaults()
            .setObject_forKey(Some(&NSString::from_str(&raw)), pref())
    };
    Some(true)
}
/// Diagnostic only. Verify a local manifest and matching DMG. Never launch it.
pub(super) fn update() -> Option<()> {
    let mut args = std::env::args_os().skip(2);
    let manifest = args.next()?;
    let dmg = args.next()?;
    if args.next().is_some() || LICENSE_KEY == UPDATE_KEY {
        return None;
    }
    let raw = read(Path::new(&manifest))?;
    let msg = checked(UPDATE_KEY, &raw)?;
    let expected = digest(msg, option_env!("NOX_BUILD_NUMBER")?.parse().ok()?)?;
    let path = Path::new(&dmg);
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    let input = std::fs::File::open(path).ok()?;
    let result = Command::new("/usr/bin/shasum")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .args(["-a", "256"])
        .stdin(input)
        .output()
        .ok()?;
    (result.status.success()
        && std::str::from_utf8(&result.stdout)
            .ok()?
            .split_ascii_whitespace()
            .next()
            == Some(expected))
    .then_some(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_foundation::{CFNumber, CFType};
    #[test]
    fn security_round_trip() {
        // SAFETY: temporary in-memory test identity. Only its public part is exported.
        unsafe {
            let bits = CFNumber::new_i32(256);
            let opts = CFDictionary::<CFString, CFType>::from_slices(
                &[kSecAttrKeyType, kSecAttrKeySizeInBits],
                &[kSecAttrKeyTypeECSECPrimeRandom.as_ref(), bits.as_ref()],
            );
            let key = SecKey::new_random_key(opts.as_opaque(), null_mut()).unwrap();
            let public = key
                .public_key()
                .unwrap()
                .external_representation(null_mut())
                .unwrap()
                .to_vec();
            let sig = key
                .signature(
                    kSecKeyAlgorithmECDSASignatureMessageX962SHA256,
                    &CFData::from_bytes(b"sample"),
                    null_mut(),
                )
                .unwrap()
                .to_vec();
            assert!(verify(&public, "sample", &sig));
            assert!(!verify(&public, "different", &sig));
        }
    }
}
