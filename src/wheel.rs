//! A mouse wheel scrolls the opposite way from the trackpad.

use std::{process, thread, time::Duration};

use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes};
use core_graphics::event::{
    CGEvent, CGEventField, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, EventField,
};
use macos_accessibility_client::accessibility::{
    application_is_trusted, application_is_trusted_with_prompt,
};

/// Each axis's deltas: in lines, in fixed-point lines and in pixels.
const AXES: [[CGEventField; 3]; 2] = [
    [
        EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_1,
        EventField::SCROLL_WHEEL_EVENT_FIXED_POINT_DELTA_AXIS_1,
        EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_1,
    ],
    [
        EventField::SCROLL_WHEEL_EVENT_DELTA_AXIS_2,
        EventField::SCROLL_WHEEL_EVENT_FIXED_POINT_DELTA_AXIS_2,
        EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_2,
    ],
];

/// Asks for the Accessibility permission, waits for it, then reverses the wheel on this thread. The
/// process exits when macOS refuses or disables the event tap, and launchd starts it again.
pub fn run() -> ! {
    application_is_trusted_with_prompt();
    // The main thread's event loop keeps the answer current.
    while !application_is_trusted() {
        thread::sleep(Duration::from_secs(1));
    }
    let tap = CGEventTap::new(
        CGEventTapLocation::Session,
        CGEventTapPlacement::HeadInsertEventTap,
        CGEventTapOptions::Default,
        vec![CGEventType::ScrollWheel],
        |_, kind, event| {
            match kind {
                CGEventType::ScrollWheel => reverse(event),
                _ => exit("macOS disabled the event tap"),
            }
            None
        },
    )
    .unwrap_or_else(|()| exit("macOS refused the event tap"));
    let source = tap
        .mach_port
        .create_runloop_source(0)
        .unwrap_or_else(|()| exit("the event tap has no run loop source"));
    CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
    CFRunLoop::run_current();
    exit("the event tap ended")
}

fn exit(reason: &str) -> ! {
    eprintln!("wheel: {reason}");
    process::exit(1)
}

/// Reverses both axes of a wheel's scroll in place; a trackpad's scroll, which is continuous, stays.
/// Setting an axis's line delta makes macOS recompute its other deltas, so those are set after it.
fn reverse(event: &CGEvent) {
    if event.get_integer_value_field(EventField::SCROLL_WHEEL_EVENT_IS_CONTINUOUS) != 0 {
        return;
    }
    for [lines, fixed, pixels] in AXES {
        let delta = (
            event.get_integer_value_field(lines),
            event.get_double_value_field(fixed),
            event.get_integer_value_field(pixels),
        );
        event.set_integer_value_field(lines, -delta.0);
        event.set_double_value_field(fixed, -delta.1);
        event.set_integer_value_field(pixels, -delta.2);
    }
}

#[cfg(test)]
mod tests {
    use core_graphics::{
        event::{CGScrollEventUnit, ScrollEventUnit},
        event_source::{CGEventSource, CGEventSourceStateID},
    };

    use super::*;

    fn scroll(unit: CGScrollEventUnit) -> CGEvent {
        let source = CGEventSource::new(CGEventSourceStateID::Private).expect("an event source");
        CGEvent::new_scroll_event(source, unit, 2, 3, -1, 0).expect("a scroll event")
    }

    /// Every delta, in the order of `AXES`.
    fn deltas(event: &CGEvent) -> [f64; 6] {
        let [a, b] = AXES.map(|[lines, fixed, pixels]| {
            [
                event.get_integer_value_field(lines) as f64,
                event.get_double_value_field(fixed),
                event.get_integer_value_field(pixels) as f64,
            ]
        });
        [a[0], a[1], a[2], b[0], b[1], b[2]]
    }

    #[test]
    fn a_wheel_reverses_on_both_axes() {
        let event = scroll(ScrollEventUnit::LINE);
        let before = deltas(&event);
        assert!(before.iter().all(|delta| *delta != 0.0), "{before:?}");
        reverse(&event);
        assert_eq!(deltas(&event), before.map(|delta| -delta));
    }

    #[test]
    fn a_trackpad_keeps_its_direction() {
        let event = scroll(ScrollEventUnit::PIXEL);
        let before = deltas(&event);
        reverse(&event);
        assert_eq!(deltas(&event), before);
    }
}
