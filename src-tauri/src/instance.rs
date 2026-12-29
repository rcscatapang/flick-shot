//! Lets only one copy of Flick run. Two copies would both answer a shortcut and
//! write to the same history.

use std::{
    fs::{self, File, TryLockError},
    io,
    path::Path,
};

use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSApplication};
use objc2_foundation::ns_string;

const FILE: &str = "flick.lock";

/// Holds the app's folder. macOS lets go of it when the process ends, also after
/// a crash, so the file that stays behind blocks nothing.
pub struct Instance(File);

impl Instance {
    /// `None` if another copy holds the folder.
    pub fn claim(folder: &Path) -> io::Result<Option<Instance>> {
        fs::create_dir_all(folder)?;
        let file = File::create(folder.join(FILE))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Instance(file))),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    /// A restart starts the new process before this one ends.
    pub fn release(&self) {
        if let Err(error) = self.0.unlock() {
            eprintln!("could not let another copy start: {error}");
        }
    }
}

/// Returns once the person closes the message.
pub fn say_already_running() {
    eprintln!("Flick is already running. Quit the other copy first.");
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let alert = NSAlert::new(mtm);
    alert.setMessageText(ns_string!("Flick is already running"));
    alert.setInformativeText(ns_string!(
        "To use this copy, quit the other one from the menu bar, then open this one again."
    ));
    NSApplication::sharedApplication(mtm).activate();
    alert.runModal();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_copy_starts_only_after_the_first_lets_go() {
        let folder = tempfile::tempdir().unwrap();
        let claim = || Instance::claim(folder.path()).unwrap();
        let first = claim().unwrap();
        assert!(claim().is_none());
        // A restart, while the old process still has the file open.
        first.release();
        let second = claim().unwrap();
        assert!(claim().is_none());
        // The end of a process closes the file.
        drop(second);
        assert!(claim().is_some());
    }
}
