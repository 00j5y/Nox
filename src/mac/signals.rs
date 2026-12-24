//! No microphone access or global input hooks. Coalesce HAL callbacks before
//! reading values on the main queue. Missing device properties are normal.
use super::*;
use nox::signals::{Audio, Power, Signal};
use objc2_core_audio::*;
use objc2_core_foundation::*;
use objc2_io_kit::*;
use std::{
    ffi::{CStr, c_void},
    ptr::{self, NonNull},
    sync::atomic::{AtomicBool, Ordering},
};
type Address = AudioObjectPropertyAddress;
const SYSTEM: u32 = kAudioObjectSystemObject as u32;
const OUTPUT: u32 = kAudioObjectPropertyScopeOutput;
const GLOBAL: u32 = kAudioObjectPropertyScopeGlobal;
fn address(key: u32, scope: u32, channel: u32) -> Address {
    Address {
        mSelector: key,
        mScope: scope,
        mElement: channel,
    }
}
fn route() -> Address {
    address(kAudioHardwarePropertyDefaultOutputDevice, GLOBAL, 0)
}
// SAFETY requirement: T must be the exact fixed-size HAL property type.
unsafe fn get<T: Copy>(id: u32, mut a: Address) -> Option<T> {
    let mut value = std::mem::MaybeUninit::<T>::uninit();
    let mut size = size_of::<T>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            id,
            NonNull::from(&mut a),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    (status == 0 && size as usize == size_of::<T>()).then(|| unsafe { value.assume_init() })
}
fn output() -> Option<Audio> {
    // SAFETY: HAL exposes the default AudioObjectID, a retained CFString,
    // Float32 scalar and UInt32 mute. Do not query arbitrary selectors.
    unsafe {
        let id = get::<u32>(SYSTEM, route()).filter(|v| *v != 0)?;
        let name = get::<*mut CFString>(id, address(kAudioObjectPropertyName, GLOBAL, 0))
            .and_then(NonNull::new)
            .map(|ptr| CFRetained::from_raw(ptr).to_string())
            .unwrap_or_else(|| "Audio output".into());
        let volume = (0..=1)
            .find_map(|ch| get::<f32>(id, address(kAudioDevicePropertyVolumeScalar, OUTPUT, ch)))
            .filter(|v| v.is_finite())
            .map(|v| (100. * v.clamp(0., 1.)).round() as u8);
        let muted =
            get::<u32>(id, address(kAudioDevicePropertyMute, OUTPUT, 0)).is_some_and(|v| v != 0);
        Some(Audio {
            id,
            name,
            volume,
            muted,
        })
    }
}
/// Volume of the current output, from 0 to 1. None when it has no control.
pub(super) fn level() -> Option<f64> {
    let audio = output()?;
    let volume = f64::from(audio.volume?) / 100.;
    Some(if audio.muted { 0. } else { volume })
}
/// Only called for the volume bar of the player.
pub(super) fn set_level(percent: u8) {
    let set = |id: u32, mut a: Address, value: *const c_void| {
        // SAFETY: both properties below hold one 32-bit value, alive for the
        // call. Outputs without the property return an error and stay as is.
        unsafe {
            AudioObjectSetPropertyData(
                id,
                NonNull::from(&mut a),
                0,
                ptr::null(),
                4,
                NonNull::new_unchecked(value.cast_mut()),
            ) == 0
        }
    };
    // SAFETY: the default output is one AudioObjectID.
    let Some(id) = unsafe { get::<u32>(SYSTEM, route()) }.filter(|v| *v != 0) else {
        return;
    };
    let volume = f32::from(percent.min(100)) / 100.;
    let channel = |ch| address(kAudioDevicePropertyVolumeScalar, OUTPUT, ch);
    let value = ptr::from_ref(&volume).cast();
    if !set(id, channel(0), value) {
        set(id, channel(1), value);
        set(id, channel(2), value);
    }
    if percent > 0 {
        let off = 0u32;
        let mute = address(kAudioDevicePropertyMute, OUTPUT, 0);
        set(id, mute, ptr::from_ref(&off).cast());
    }
}
fn field<'a>(dict: &'a CFDictionary, key: &CStr) -> Option<&'a CFType> {
    let k = CFString::from_str(key.to_str().ok()?);
    // SAFETY: borrowed CF values are valid while this IOPS dictionary is alive.
    unsafe {
        dict.value(ptr::from_ref(&*k).cast())
            .cast::<CFType>()
            .as_ref()
    }
}
pub(super) fn battery() -> Option<Power> {
    let info = IOPSCopyPowerSourcesInfo()?;
    // SAFETY: handles originate from the same live IOPS snapshot.
    let list = unsafe { IOPSCopyPowerSourcesList(Some(&info))? };
    for i in 0..list.count() {
        let d = unsafe {
            let ps = list.value_at_index(i).cast::<CFType>().as_ref()?;
            IOPSGetPowerSourceDescription(Some(&info), Some(ps))?
        };
        let string = |key| Some(field(&d, key)?.downcast_ref::<CFString>()?.to_string());
        if string(kIOPSTypeKey).as_deref() != Some("InternalBattery") {
            continue;
        }
        let number = |key| field(&d, key)?.downcast_ref::<CFNumber>()?.as_i64();
        return Power::from_counts(
            number(kIOPSCurrentCapacityKey)?,
            number(kIOPSMaxCapacityKey)?,
            string(kIOPSPowerSourceStateKey)? == "AC Power",
            field(&d, kIOPSIsChargingKey)?
                .downcast_ref::<CFBoolean>()?
                .as_bool(),
        );
    }
    None
}
fn devices() -> Address {
    address(kAudioHardwarePropertyDevices, GLOBAL, 0)
}
fn bluetooth() -> Option<Vec<(u32, String)>> {
    let mut prop = devices();
    let mut size = 0u32;
    // SAFETY: this selector returns an array of AudioObjectIDs (UInt32).
    // Pass exactly the allocated capacity and discard raced snapshots.
    unsafe {
        if AudioObjectGetPropertyDataSize(
            SYSTEM,
            NonNull::from(&mut prop),
            0,
            ptr::null(),
            NonNull::from(&mut size),
        ) != 0
            || size > 1024
            || !size.is_multiple_of(4)
        {
            return None;
        }
        if size == 0 {
            return Some(Vec::new());
        }
        let mut ids = vec![0u32; size as usize / 4];
        if AudioObjectGetPropertyData(
            SYSTEM,
            NonNull::from(&mut prop),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::new(ids.as_mut_ptr().cast())?,
        ) != 0
            || size as usize != ids.len() * 4
        {
            return None;
        }
        let mut active = Vec::new();
        for id in ids {
            let Some(t) = get::<u32>(id, address(kAudioDevicePropertyTransportType, GLOBAL, 0))
            else {
                continue;
            };
            if (t == kAudioDeviceTransportTypeBluetooth
                || t == kAudioDeviceTransportTypeBluetoothLE)
                && get::<u32>(id, address(kAudioDevicePropertyDeviceIsAlive, GLOBAL, 0)) == Some(1)
            {
                let name = get::<*mut CFString>(id, address(kAudioObjectPropertyName, GLOBAL, 0))
                    .and_then(NonNull::new)
                    .map(|p| {
                        CFRetained::from_raw(p)
                            .to_string()
                            .chars()
                            .filter(|c| !c.is_control())
                            .take(80)
                            .collect()
                    })
                    .unwrap_or_else(|| "Audio device".into());
                active.push((id, name));
            }
        }
        Some(active)
    }
}
static DEVICES_CHANGED: AtomicBool = AtomicBool::new(false);
unsafe extern "C-unwind" fn changed(id: u32, _: u32, _: NonNull<Address>, _: *mut c_void) -> i32 {
    if id == SYSTEM {
        DEVICES_CHANGED.store(true, Ordering::Relaxed)
    }
    static PENDING: AtomicBool = AtomicBool::new(false);
    if !PENDING.swap(true, Ordering::Relaxed) {
        dispatch2::DispatchQueue::main().exec_async(|| {
            PENDING.store(false, Ordering::Relaxed);
            controller::with_owner(|d| d.signals(false));
        });
    }
    0
}
unsafe extern "C-unwind" fn power_changed(_: *mut c_void) {
    controller::with_owner(|d| d.signals(true))
}
fn listen(id: u32, mut a: Address, add: bool) -> bool {
    let op = if add {
        AudioObjectAddPropertyListener
    } else {
        AudioObjectRemovePropertyListener
    };
    // SAFETY: static callback, no borrowed context.
    unsafe { op(id, NonNull::from(&mut a), Some(changed), ptr::null_mut()) == 0 }
}
fn device(id: u32, add: bool) {
    for (selector, ch) in [
        (kAudioDevicePropertyVolumeScalar, 0),
        (kAudioDevicePropertyVolumeScalar, 1),
        (kAudioDevicePropertyMute, 0),
    ] {
        listen(id, address(selector, OUTPUT, ch), add);
    }
}
#[derive(Default)]
pub(super) struct Sources {
    source: Option<CFRetained<CFRunLoopSource>>,
    watching: bool,
    watching_devices: bool,
    bluetooth: Option<Vec<(u32, String)>>,
    audio: Option<Audio>,
    power: Option<Power>,
}
impl Sources {
    pub(super) fn earphones(&self) -> Option<String> {
        self.bluetooth.as_ref()?.first().map(|(_, n)| n.clone())
    }
    pub(super) fn has(&self, name: &str) -> bool {
        let all = self.bluetooth.as_deref().unwrap_or_default();
        all.iter().any(|(_, n)| n == name)
    }
    pub(super) fn configure(&mut self) {
        if let Some(s) = self.source.take() {
            s.invalidate()
        }
        if self.watching_devices {
            listen(SYSTEM, devices(), false);
            self.watching_devices = false;
            self.bluetooth = None;
        }
        if self.watching {
            listen(SYSTEM, route(), false);
            self.watching = false;
        }
        if let Some(a) = self.audio.take() {
            device(a.id, false)
        }
        self.power = None;
        if !settings::on("NoPower")
            && let Some(main) = CFRunLoop::main()
        {
            // SAFETY: source installed on the AppKit thread, context unused.
            unsafe {
                self.source =
                    IOPSNotificationCreateRunLoopSource(Some(power_changed), ptr::null_mut());
                if let Some(s) = &self.source {
                    main.add_source(Some(s), kCFRunLoopDefaultMode);
                    self.power = battery();
                }
            }
        }
        if !settings::on("NoBluetooth") {
            self.watching_devices = listen(SYSTEM, devices(), true);
            if self.watching_devices {
                self.bluetooth = bluetooth()
            }
        }
        if !settings::on("NoVolume") {
            self.watching = listen(SYSTEM, route(), true);
            if self.watching {
                self.refresh(false);
            }
        }
    }
    fn refresh(&mut self, power: bool) -> Option<Signal> {
        if power && self.source.is_some() {
            let next = battery()?;
            next.change(self.power.replace(next)?)
        } else if !power && self.watching {
            let next = output();
            if self.audio.as_ref().map(|a| a.id) != next.as_ref().map(|a| a.id) {
                if let Some(a) = &self.audio {
                    device(a.id, false)
                }
                if let Some(a) = &next {
                    device(a.id, true)
                }
            }
            let old = std::mem::replace(&mut self.audio, next)?;
            self.audio.as_ref()?.change(&old)
        } else {
            None
        }
    }
}
impl Delegate {
    fn signals(&self, power: bool) {
        let mut accessory = None;
        let change = {
            let mut sources = self.ivars().sources.borrow_mut();
            let audio = sources.refresh(power);
            if !power
                && DEVICES_CHANGED.swap(false, Ordering::Relaxed)
                && sources.watching_devices
                && let Some(next) = bluetooth()
            {
                accessory = sources
                    .bluetooth
                    .as_ref()
                    .and_then(|old| nox::signals::bluetooth_change(old, &next))
                    // Headsets appear once per direction, with one name.
                    .filter(|(_, name, here)| *here > 0. || !next.iter().any(|(_, n)| n == name));
                sources.bluetooth = Some(next);
            }
            audio
        };
        if let Some((_, name, here)) = accessory {
            if here > 0. {
                self.arrive(name)
            } else {
                self.leave(name)
            }
            return;
        }
        if let Some((title, name, value)) = change {
            if title == "Audio output" && self.ivars().ears.quiet() {
                return;
            }
            self.ivars().deck.borrow_mut().notice(
                controller::now(),
                title,
                name,
                value,
                if power { 3200 } else { 1450 },
            );
            self.pump()
        }
    }
}
pub(super) fn audio_label() -> Option<String> {
    output().map(|a| a.name)
}
