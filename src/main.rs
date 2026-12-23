//! Two adjustments to macOS: a mouse wheel scrolls the opposite way from the trackpad, and external
//! displays follow the built-in display's brightness.

mod brightness;
mod wheel;

use std::thread;

use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;

fn main() {
    let main_thread = MainThreadMarker::new().expect("main runs on the main thread");
    let app = NSApplication::sharedApplication(main_thread);
    thread::spawn(wheel::run);
    brightness::follow();
    // AppKit's event loop delivers changes of brightness, displays and permissions.
    app.run();
}
