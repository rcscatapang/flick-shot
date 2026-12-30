//! The sound of a capture.

use std::sync::LazyLock;

use objc2_foundation::{NSString, NSURL};

/// The one that macOS plays for its own screenshots.
const FILE: &str = "/System/Library/Components/CoreAudio.component/Contents/SharedSupport/SystemSounds/system/Screen Capture.aif";

/// `None` if this macOS keeps the sound somewhere else.
static CAPTURE: LazyLock<Option<u32>> = LazyLock::new(load_capture);

fn load_capture() -> Option<u32> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(FILE));
    let mut sound = 0;
    // SAFETY: an `NSURL` is a `CFURLRef` too, and `sound` outlives the call.
    let status = unsafe { AudioServicesCreateSystemSoundID(&url, &mut sound) };
    if status != 0 {
        eprintln!("could not load the sound of a capture: error {status}");
        return None;
    }
    Some(sound)
}

/// Returns at once. The sound has the volume of alerts, and is silent when a
/// person turned off the sound effects of macOS.
pub fn play_capture() {
    if let Some(sound) = *CAPTURE {
        // SAFETY: the sound was loaded, and nothing unloads it.
        unsafe { AudioServicesPlaySystemSound(sound) };
    }
}

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioServicesCreateSystemSoundID(file: &NSURL, sound: &mut u32) -> i32;
    fn AudioServicesPlaySystemSound(sound: u32);
}
