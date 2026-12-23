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
fn field<'a>(dict: &'a CFDictionary, key: &CStr) -> Option<&'a CFType> {
    let k = CFString::from_str(key.to_str().ok()?);
    // SAFETY: borrowed CF values are valid while this IOPS dictionary is alive.
    unsafe {
        dict.value(ptr::from_ref(&*k).cast())
            .cast::<CFType>()
            .as_ref()
    }
}
fn battery() -> Option<Power> {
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
unsafe extern "C-unwind" fn changed(_: u32, _: u32, _: NonNull<Address>, _: *mut c_void) -> i32 {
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
    audio: Option<Audio>,
    power: Option<Power>,
}
impl Sources {
    pub(super) fn configure(&mut self) {
        if let Some(s) = self.source.take() {
            s.invalidate()
        }
        if self.watching {
            listen(SYSTEM, route(), false);
            self.watching = false;
        }
        if let Some(a) = self.audio.take() {
            device(a.id, false)
        }
        self.power = None;
        if settings::on("PowerHUD")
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
        if settings::on("AudioHUD") {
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
        let change = self.ivars().sources.borrow_mut().refresh(power);
        if let Some((title, name, value)) = change {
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
pub(super) fn power_label() -> Option<String> {
    battery().map(Power::label)
}
pub(super) fn audio_label() -> Option<String> {
    output().map(|a| a.name)
}
