//! External displays follow the built-in display's brightness, over DDC/CI.

use std::{
    ffi::c_void,
    ptr,
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, Thread},
};

use core_graphics::display::{
    CGDirectDisplayID, CGDisplay, CGDisplayChangeSummaryFlags,
    CGDisplayRegisterReconfigurationCallback,
};
use ddc::{Ddc, DdcHost};
use ddc_macos::{Error, Monitor};

/// The DDC/CI feature code of a display's brightness.
const LUMINANCE: u8 = 0x10;

/// How often at most a change is set and read back: DDC/CI loses a command now and then.
const TRIES: usize = 5;

/// A `CFNotificationCallback`.
type Callback = extern "C" fn(
    center: *const c_void,
    observer: *const c_void,
    name: *const c_void,
    object: *const c_void,
    info: *const c_void,
);

#[link(name = "DisplayServices", kind = "framework")]
unsafe extern "C" {
    fn DisplayServicesGetBrightness(display: CGDirectDisplayID, level: *mut f32) -> i32;
    fn DisplayServicesRegisterForBrightnessChangeNotifications(
        display: CGDirectDisplayID,
        observer: *const c_void,
        callback: Callback,
    ) -> i32;
    fn DisplayServicesUnregisterForBrightnessChangeNotifications(
        display: CGDirectDisplayID,
        observer: *const c_void,
    ) -> i32;
}

/// Whether the external displays need listing again.
static STALE: AtomicBool = AtomicBool::new(true);

/// The thread that sets the external displays when unparked; changes meanwhile count as one.
static WORKER: LazyLock<Thread> = LazyLock::new(|| thread::spawn(work).thread().clone());

/// Follows the built-in display while the main thread's event loop runs.
pub fn follow() {
    unsafe { CGDisplayRegisterReconfigurationCallback(displays_changed, ptr::null()) };
    observe();
}

/// Observes the built-in display's brightness, and sets the external displays once.
fn observe() {
    if let Some(display) = builtin() {
        unsafe {
            DisplayServicesUnregisterForBrightnessChangeNotifications(display, ptr::null());
            DisplayServicesRegisterForBrightnessChangeNotifications(
                display,
                ptr::null(),
                brightness_changed,
            );
        }
    }
    WORKER.unpark();
}

extern "C" fn brightness_changed(
    _: *const c_void,
    _: *const c_void,
    _: *const c_void,
    _: *const c_void,
    _: *const c_void,
) {
    WORKER.unpark();
}

unsafe extern "C" fn displays_changed(_: CGDirectDisplayID, flags: u32, _: *const c_void) {
    let flags = CGDisplayChangeSummaryFlags::from_bits_retain(flags);
    if !flags.contains(CGDisplayChangeSummaryFlags::kCGDisplayBeginConfigurationFlag) {
        STALE.store(true, Ordering::Relaxed);
        observe();
    }
}

/// The built-in display, absent while the lid is closed.
fn builtin() -> Option<CGDirectDisplayID> {
    let displays = CGDisplay::active_displays().ok()?;
    displays
        .into_iter()
        .find(|&display| CGDisplay::new(display).is_builtin())
}

/// The built-in display's brightness, from 0 to 1.
fn level() -> Option<f32> {
    let mut level = 0.0;
    (unsafe { DisplayServicesGetBrightness(builtin()?, &mut level) } == 0).then_some(level)
}

/// Waits for a change, then sets the external displays until they have the brightness.
fn work() -> ! {
    let mut monitors = Vec::new();
    loop {
        thread::park();
        let mut result = Ok(false);
        for _ in 0..TRIES {
            result = sync(&mut monitors);
            if let Ok(true) = result {
                break;
            }
        }
        if let Err(error) = result {
            STALE.store(true, Ordering::Relaxed);
            eprintln!("brightness: {error}");
        }
    }
}

/// Sets the external displays to the built-in display's brightness; whether all had it already.
fn sync(monitors: &mut Vec<Monitor>) -> Result<bool, Error> {
    if STALE.swap(false, Ordering::Relaxed) {
        *monitors = Monitor::enumerate()?;
    }
    let Some(level) = level() else {
        return Ok(true);
    };
    let same: Vec<_> = monitors
        .iter_mut()
        .map(|monitor| set(monitor, level))
        .collect();
    same.into_iter().try_fold(true, |all, same| Ok(all & same?))
}

/// Sets `monitor` to `level`, from 0 to 1, of its maximum; whether it had it already. `sleep` waits
/// until the display takes a command after the previous one.
fn set(monitor: &mut Monitor, level: f32) -> Result<bool, Error> {
    monitor.sleep();
    let brightness = monitor.get_vcp_feature(LUMINANCE)?;
    let target = (level * f32::from(brightness.maximum())).round() as u16;
    if brightness.value() == target {
        return Ok(true);
    }
    monitor.sleep();
    monitor.set_vcp_feature(LUMINANCE, target)?;
    Ok(false)
}
