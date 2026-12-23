//! On-demand CPU, memory and network reading. No timer, thread or subprocess.
//! State is one small snapshot, refreshed only when the caller asks for it.
use nox::{icon::Icon, scene::Stat};
use std::{
    fmt::Write,
    time::{Duration, Instant},
};

/// Several panels may ask for the same tick: reuse the text below this gap.
const REUSE: Duration = Duration::from_millis(500);
/// Beyond this gap the view was hidden: restart instead of averaging the past.
const STALE: Duration = Duration::from_secs(5);

type Ticks = [u32; 4]; // user, system, idle, nice
const IDLE: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Link {
    index: u16,
    // Third-party apps get byte counters rounded to 1 KiB and cut to 32 bits.
    down: u32,
    up: u32,
}

#[derive(Default)]
struct Reading {
    ticks: Option<Ticks>,
    /// Used and installed bytes.
    memory: Option<(u64, u64)>,
    links: Option<Vec<Link>>,
}

struct Snapshot {
    at: Instant,
    ticks: Option<Ticks>,
    links: Option<Vec<Link>>,
    cpu: Option<f64>,
    shown: Shown,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Shown {
    pub title: String,
    pub detail: String,
    /// Whole-machine CPU load in 0..=1.
    pub load: f64,
    pub stats: Vec<Stat>,
}

/// Current reading, as text and as gauges. Main thread or any other.
#[cfg(target_os = "macos")]
pub(super) fn sample() -> Shown {
    use std::sync::{Mutex, PoisonError};
    static LAST: Mutex<Option<Snapshot>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let now = Instant::now();
    if let Some(s) = last.as_ref().filter(|s| now - s.at < REUSE) {
        return s.shown.clone();
    }
    let next = advance(last.take(), now, sys::read());
    let shown = next.shown.clone();
    *last = Some(next);
    shown
}

fn advance(previous: Option<Snapshot>, now: Instant, new: Reading) -> Snapshot {
    let old = previous.filter(|s| now.saturating_duration_since(s.at) <= STALE);
    let mut cpu = None;
    let mut rate = None;
    if let Some(old) = &old {
        // macOS may serve a cached reading under load: keep the last known value.
        cpu = old.ticks.zip(new.ticks).and_then(|(a, b)| load(a, b));
        cpu = cpu.or(old.cpu.filter(|_| new.ticks.is_some()));
        let seconds = now.saturating_duration_since(old.at).as_secs_f64();
        if let (Some(a), Some(b)) = (&old.links, &new.links)
            && seconds > 0.
        {
            let (down, up) = traffic(a, b);
            rate = Some((down as f64 / seconds, up as f64 / seconds));
        }
    }
    let title = match cpu {
        Some(v) => format!("CPU {:.0}%", v * 100.),
        None => "CPU …".into(),
    };
    let mut stats = vec![Stat::gauge(
        Icon::Chip,
        "CPU",
        cpu.map_or("…".into(), |v| format!("{:.0}%", v * 100.)),
        cpu.unwrap_or(0.),
    )];
    if let Some((used, total)) = new.memory {
        let value = format!("{:.1} GB", gib(used));
        let ratio = used as f64 / total as f64;
        stats.push(Stat::gauge(Icon::Memory, "RAM", value, ratio));
    }
    if new.links.is_some() {
        let (down, up) = rate.map_or(("…".into(), "…".into()), |(down, up)| {
            (speed(down), speed(up))
        });
        stats.push(Stat::pair(
            Icon::Traffic,
            "NET",
            format!("↓ {down}"),
            format!("↑ {up}"),
        ));
    }
    let mut detail = match new.memory {
        Some((used, total)) => format!("RAM {:.1}/{:.0} GB", gib(used), gib(total)),
        None => "RAM n/a".into(),
    };
    if let Some((down, up)) = rate {
        // Writing to a String cannot fail.
        let _ = write!(detail, " · ↓{} ↑{}", speed(down), speed(up));
    }
    Snapshot {
        at: now,
        ticks: new.ticks,
        links: new.links,
        cpu,
        shown: Shown {
            title,
            detail,
            load: cpu.unwrap_or(0.),
            stats,
        },
    }
}

/// Counters wrap at 32 bits. A half-range jump means that one went backwards.
fn delta(old: u32, new: u32) -> Option<u32> {
    let d = new.wrapping_sub(old);
    (d <= u32::MAX / 2).then_some(d)
}

fn load(old: Ticks, new: Ticks) -> Option<f64> {
    let mut total = 0_u64;
    let mut idle = 0;
    for i in 0..4 {
        let d = u64::from(delta(old[i], new[i])?);
        total += d;
        if i == IDLE {
            idle = d;
        }
    }
    (total > 0).then(|| (total - idle) as f64 / total as f64)
}

/// Interfaces are matched one by one: a new or reset one adds nothing this time.
fn traffic(old: &[Link], new: &[Link]) -> (u64, u64) {
    let mut sum = (0, 0);
    for n in new {
        if let Some(o) = old.iter().find(|o| o.index == n.index) {
            sum.0 += u64::from(delta(o.down, n.down).unwrap_or(0));
            sum.1 += u64::from(delta(o.up, n.up).unwrap_or(0));
        }
    }
    sum
}

/// Memory uses binary units labelled GB, as macOS does for installed RAM.
fn gib(bytes: u64) -> f64 {
    bytes as f64 / (1_u64 << 30) as f64
}

/// Network uses decimal units. Thresholds sit where rounding changes the unit.
fn speed(rate: f64) -> String {
    if rate < 999_500. {
        format!("{:.0} KB/s", rate / 1e3)
    } else if rate < 99_950_000. {
        format!("{:.1} MB/s", rate / 1e6)
    } else if rate < 999_500_000. {
        format!("{:.0} MB/s", rate / 1e6)
    } else {
        format!("{:.1} GB/s", rate / 1e9)
    }
}

// Layout of `struct if_msghdr2`, checked against libc at compile time in `sys`.
const INDEX: usize = 12;
const DOWN: usize = 96;
const UP: usize = 104;
const HEADER: usize = 160;
const LINK_MESSAGE: u8 = 0x12;

/// Reads the NET_RT_IFLIST2 dump. `None` if a message is malformed.
fn links(mut dump: &[u8]) -> Option<Vec<Link>> {
    let mut out = Vec::new();
    while !dump.is_empty() {
        let size = usize::from(u16::from_ne_bytes(bytes(dump, 0)?));
        if size < 4 {
            return None;
        }
        let message = dump.get(..size)?;
        dump = &dump[size..];
        // A sockaddr_dl follows the header: name length at 5, name at 8.
        if message[3] == LINK_MESSAGE {
            let name = message.get(HEADER + 8..)?;
            let name = name.get(..usize::from(message[HEADER + 5]))?;
            if physical(name) {
                out.push(Link {
                    index: u16::from_ne_bytes(bytes(message, INDEX)?),
                    down: u64::from_ne_bytes(bytes(message, DOWN)?) as u32,
                    up: u64::from_ne_bytes(bytes(message, UP)?) as u32,
                });
            }
        }
    }
    Some(out)
}

fn bytes<const N: usize>(from: &[u8], at: usize) -> Option<[u8; N]> {
    from.get(at..at + N)?.try_into().ok()
}

/// Ethernet and Wi-Fi only. VPN, bridge and loopback would count bytes twice.
fn physical(name: &[u8]) -> bool {
    name.strip_prefix(b"en")
        .is_some_and(|n| !n.is_empty() && n.iter().all(u8::is_ascii_digit))
}

#[cfg(target_os = "macos")]
mod sys {
    use super::{Reading, Ticks};
    use std::{
        mem::{offset_of, size_of, zeroed},
        ptr::null_mut,
        sync::OnceLock,
    };

    const _: () = {
        use libc::{if_data64 as D, if_msghdr2 as M, sockaddr_dl as S};
        assert!(offset_of!(M, ifm_type) == 3 && offset_of!(M, ifm_index) == super::INDEX);
        assert!(offset_of!(M, ifm_data) + offset_of!(D, ifi_ibytes) == super::DOWN);
        assert!(offset_of!(M, ifm_data) + offset_of!(D, ifi_obytes) == super::UP);
        assert!(size_of::<M>() == super::HEADER);
        assert!(offset_of!(S, sdl_nlen) == 5 && offset_of!(S, sdl_data) == 8);
        assert!(libc::RTM_IFINFO2 as u8 == super::LINK_MESSAGE);
        assert!(libc::CPU_STATE_IDLE as usize == super::IDLE);
        assert!(size_of::<Ticks>() == size_of::<libc::host_cpu_load_info>());
    };

    // Public in <mach/mach_init.h> and <mach/vm_page_size.h>. libc deprecates
    // the first in favour of another crate and omits the second.
    unsafe extern "C" {
        fn mach_host_self() -> libc::mach_port_t;
        static vm_kernel_page_size: libc::vm_size_t;
    }

    fn host() -> libc::mach_port_t {
        static HOST: OnceLock<libc::mach_port_t> = OnceLock::new();
        // SAFETY: no precondition. Asked once, as each call adds a port reference.
        *HOST.get_or_init(|| unsafe { mach_host_self() })
    }

    pub(super) fn read() -> Reading {
        Reading {
            ticks: ticks(),
            memory: memory(),
            links: dump().as_deref().and_then(super::links),
        }
    }

    fn ticks() -> Option<Ticks> {
        let mut ticks = Ticks::default();
        let mut count = libc::HOST_CPU_LOAD_INFO_COUNT;
        // SAFETY: the array has the asserted size and `count` is its length.
        let status = unsafe {
            libc::host_statistics(
                host(),
                libc::HOST_CPU_LOAD_INFO,
                ticks.as_mut_ptr().cast(),
                &mut count,
            )
        };
        (status == libc::KERN_SUCCESS && count >= 4).then_some(ticks)
    }

    fn memory() -> Option<(u64, u64)> {
        // SAFETY: plain integers, for which zero is a valid value.
        let mut vm: libc::vm_statistics64 = unsafe { zeroed() };
        let mut count = libc::HOST_VM_INFO64_COUNT;
        // SAFETY: `count` is the structure length. The kernel writes at most that.
        let status = unsafe {
            libc::host_statistics64(
                host(),
                libc::HOST_VM_INFO64,
                (&raw mut vm).cast(),
                &mut count,
            )
        };
        // An older kernel fills fewer fields: require the last one read here.
        let needed = offset_of!(libc::vm_statistics64, internal_page_count) / 4 + 1;
        if status != libc::KERN_SUCCESS || (count as usize) < needed {
            return None;
        }
        let mut total = 0_u64;
        let mut size = size_of::<u64>();
        // SAFETY: hw.memsize is a 64-bit integer and `size` its capacity.
        let status = unsafe {
            libc::sysctlbyname(
                c"hw.memsize".as_ptr(),
                (&raw mut total).cast(),
                &mut size,
                null_mut(),
                0,
            )
        };
        if status != 0 || size != size_of::<u64>() || total == 0 {
            return None;
        }
        // App memory + wired + compressed.
        let app = u64::from(vm.internal_page_count).saturating_sub(vm.purgeable_count.into());
        let pages = app + u64::from(vm.wire_count) + u64::from(vm.compressor_page_count);
        // SAFETY: constant initialised by the system library before main.
        let page = unsafe { vm_kernel_page_size } as u64;
        Some(((pages * page).min(total), total))
    }

    fn dump() -> Option<Vec<u8>> {
        let mut mib = [libc::CTL_NET, libc::PF_ROUTE, 0, 0, libc::NET_RT_IFLIST2, 0];
        let mut call = |to: *mut libc::c_void, size: &mut usize| {
            // SAFETY: `to` is null to ask for the size, or has `size` writable bytes.
            unsafe { libc::sysctl(mib.as_mut_ptr(), mib.len() as u32, to, size, null_mut(), 0) }
        };
        // An interface can appear between the two calls: ask again if so.
        for _ in 0..3 {
            let mut size = 0;
            if call(null_mut(), &mut size) != 0 {
                return None;
            }
            size += 1024;
            let mut buffer = vec![0_u8; size];
            if call(buffer.as_mut_ptr().cast(), &mut size) == 0 {
                buffer.truncate(size);
                return Some(buffer);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(kind: u8, index: u16, name: &str, down: u64, up: u64) -> Vec<u8> {
        let mut m = vec![0; HEADER + 20];
        let size = m.len() as u16;
        m[..2].copy_from_slice(&size.to_ne_bytes());
        m[3] = kind;
        m[INDEX..INDEX + 2].copy_from_slice(&index.to_ne_bytes());
        m[DOWN..DOWN + 8].copy_from_slice(&down.to_ne_bytes());
        m[UP..UP + 8].copy_from_slice(&up.to_ne_bytes());
        m[HEADER + 5] = name.len() as u8;
        m[HEADER + 8..HEADER + 8 + name.len()].copy_from_slice(name.as_bytes());
        m
    }
    fn reading(ticks: Ticks, down: u32, up: u32) -> Reading {
        Reading {
            ticks: Some(ticks),
            memory: Some((10 << 30, 16 << 30)),
            links: Some(vec![Link { index: 4, down, up }]),
        }
    }

    #[test]
    fn first_reading_has_no_invented_rate() {
        let s = advance(None, Instant::now(), reading([9, 9, 9, 9], 5, 5));
        assert_eq!(s.shown.title, "CPU …");
        assert_eq!(s.shown.detail, "RAM 10.0/16 GB");
        assert_eq!(s.shown.load, 0.);
        assert_eq!(s.shown.stats[2].value, "↓ …");
    }
    #[test]
    fn second_reading_uses_real_elapsed_time() {
        let t = Instant::now();
        let s = advance(None, t, reading([0; 4], 0, 0));
        let new = reading([20, 5, 75, 0], 2_400_000, 160_000);
        let s = advance(Some(s), t + Duration::from_secs(2), new);
        assert_eq!(s.shown.title, "CPU 25%");
        assert_eq!(s.shown.detail, "RAM 10.0/16 GB · ↓1.2 MB/s ↑80 KB/s");
        assert_eq!(s.shown.load, 0.25);
        let values: Vec<_> = s.shown.stats.iter().map(|s| s.value.as_str()).collect();
        assert_eq!(values, ["25%", "10.0 GB", "↓ 1.2 MB/s"]);
        assert_eq!(s.shown.stats[2].other.as_deref(), Some("↑ 80 KB/s"));
    }
    #[test]
    fn hidden_period_is_not_averaged() {
        let t = Instant::now();
        let s = advance(None, t, reading([0; 4], 0, 0));
        let new = reading([50, 0, 50, 0], 9000, 0);
        let s = advance(Some(s), t + Duration::from_secs(60), new);
        assert_eq!(s.shown.title, "CPU …");
        assert!(!s.shown.detail.contains('↓'));
    }
    #[test]
    fn cached_counters_keep_last_load_but_failure_does_not() {
        let t = Instant::now();
        let at = |s| t + Duration::from_secs(s);
        let s = advance(None, t, reading([0; 4], 0, 0));
        let s = advance(Some(s), at(2), reading([50, 0, 50, 0], 0, 0));
        let s = advance(Some(s), at(4), reading([50, 0, 50, 0], 0, 0));
        assert_eq!(s.shown.load, 0.5);
        let s = advance(Some(s), at(6), Reading::default());
        assert_eq!(s.shown.detail, "RAM n/a");
        assert_eq!((s.shown.load, s.shown.stats.len()), (0., 1));
    }
    #[test]
    fn counters_wrap_and_reject_regressions() {
        let near = u32::MAX - 9;
        assert_eq!(load([near, 0, near, 0], [20, 0, 60, 0]), Some(0.3));
        assert_eq!(load([1; 4], [1; 4]), None);
        assert_eq!(load([5; 4], [6, 6, 4, 6]), None);
        let link = |index, down, up| Link { index, down, up };
        let old = [link(1, near, 500), link(2, 7, 7)];
        // 1 wraps then goes backwards, 2 disappears, 3 is new.
        let new = [link(1, 90, 100), link(3, 9_000_000, 9_000_000)];
        assert_eq!(traffic(&old, &new), (100, 0));
    }
    #[test]
    fn dump_keeps_physical_interfaces_only() {
        let big = (3_u64 << 32) + 2048;
        let mut dump = message(LINK_MESSAGE, 1, "lo0", 9, 9);
        dump.extend([4_u16.to_ne_bytes(), [5, 0x0c]].concat());
        dump.extend(message(LINK_MESSAGE, 4, "en0", big, 1024));
        dump.extend(message(0x0e, 4, "en0", 1, 1));
        for name in ["utun3", "bridge0", "awdl0", "en", "enx"] {
            dump.extend(message(LINK_MESSAGE, 9, name, 9, 9));
        }
        let up = 1024;
        assert_eq!(
            links(&dump),
            Some(vec![Link {
                index: 4,
                down: 2048,
                up
            }])
        );
        assert_eq!(links(&[]), Some(vec![]));
    }
    #[test]
    fn malformed_dump_is_refused() {
        let whole = message(LINK_MESSAGE, 4, "en0", 1, 1);
        for end in 1..whole.len() {
            assert_eq!(links(&whole[..end]), None);
        }
        assert_eq!(links(&[0; 8]), None);
        let mut long_name = whole.clone();
        long_name[HEADER + 5] = 255;
        assert_eq!(links(&long_name), None);
        let mut short = whole;
        short.truncate(100);
        short[..2].copy_from_slice(&100_u16.to_ne_bytes());
        assert_eq!(links(&short), None);
    }
    #[test]
    fn speed_changes_unit_without_four_digits() {
        for (rate, text) in [
            (0., "0 KB/s"),
            (999_499., "999 KB/s"),
            (999_500., "1.0 MB/s"),
            (99_949_999., "99.9 MB/s"),
            (99_950_000., "100 MB/s"),
            (999_500_000., "1.0 GB/s"),
        ] {
            assert_eq!(speed(rate), text);
        }
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn live_reading_on_this_mac() {
        let text = sample().detail;
        assert!(text.contains(" GB"), "{text}");
        for _ in 0..5 {
            std::thread::sleep(REUSE + Duration::from_millis(100));
            let Shown {
                title,
                detail: text,
                load,
                ..
            } = sample();
            assert!((0. ..=1.).contains(&load) && text.contains('↓'), "{text}");
            if title.ends_with('%') {
                return;
            }
        }
        panic!("no CPU reading");
    }
}
