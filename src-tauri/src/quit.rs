//! Ends Flick. Editors with unsaved changes ask first.
//!
//! The menu bar item, Command+Q, the Dock, and logging out all come here.

use std::{
    ffi::CStr,
    mem,
    sync::{Mutex, MutexGuard, OnceLock, PoisonError},
};

use objc2::{
    ffi::class_addMethod,
    runtime::{AnyClass, AnyObject, Imp, Sel},
    sel, MainThreadMarker,
};
use objc2_app_kit::{NSApplication, NSApplicationTerminateReply};
use tauri::{AppHandle, Manager, State, WebviewWindow};

use crate::editor;

#[derive(Clone, Copy)]
pub enum End {
    Quit,
    Restart,
}

/// Holds how to end while editors still ask.
#[derive(Default)]
pub struct Quitting(Mutex<Option<End>>);

impl Quitting {
    fn lock(&self) -> MutexGuard<'_, Option<End>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Ends Flick once every editor is closed.
pub fn start(app: &AppHandle, end: End) {
    let editors = editors(app);
    if editors.is_empty() {
        return finish(app, end);
    }
    *app.state::<Quitting>().lock() = Some(end);
    for window in editors {
        // The page closes itself if nothing changed, and asks otherwise.
        let asked = window
            .unminimize()
            .and_then(|()| window.set_focus())
            .and_then(|()| window.close());
        if let Err(error) = asked {
            eprintln!("could not close an editor: {error}");
        }
    }
}

/// Goes on after the window with the label `closed` is gone.
pub fn go_on(app: &AppHandle, closed: &str) {
    let Some(end) = *app.state::<Quitting>().lock() else {
        return;
    };
    // The closed window is still in the list until its last event is over.
    if editors(app).iter().all(|window| window.label() == closed) {
        finish(app, end);
    }
}

fn finish(app: &AppHandle, end: End) {
    match end {
        End::Quit => app.exit(0),
        End::Restart => app.request_restart(),
    }
}

fn editors(app: &AppHandle) -> Vec<WebviewWindow> {
    app.webview_windows()
        .into_values()
        .filter(|window| window.label().starts_with(editor::LABEL))
        .collect()
}

/// A person chose to go on editing.
#[tauri::command]
pub fn stay_open(quitting: State<Quitting>) {
    *quitting.lock() = None;
}

type Answer = extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> NSApplicationTerminateReply;

static APP: OnceLock<AppHandle> = OnceLock::new();

/// Command+Q, the Dock, and a logout ask AppKit to end the app, and Tauri has no
/// event for that. AppKit asks the app's delegate, so this adds the answer to it.
pub fn listen(app: &AppHandle) {
    const TYPES: &CStr = c"Q@:@";

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(delegate) = NSApplication::sharedApplication(mtm).delegate() else {
        return eprintln!("macOS can quit Flick without a question: there is no delegate");
    };
    if APP.set(app.clone()).is_err() {
        return;
    }
    let delegate: &AnyObject = (*delegate).as_ref();
    let class: *const AnyClass = delegate.class();
    let answer: Answer = should_terminate;
    // SAFETY: the function has the arguments and the result that AppKit documents
    // for this method, and `TYPES` describes them.
    let added = unsafe {
        class_addMethod(
            class.cast_mut(),
            sel!(applicationShouldTerminate:),
            mem::transmute::<Answer, Imp>(answer),
            TYPES.as_ptr(),
        )
    };
    if !added.as_bool() {
        eprintln!("macOS can quit Flick without a question: the delegate has its own answer");
    }
}

extern "C-unwind" fn should_terminate(
    _: &AnyObject,
    _: Sel,
    _: &AnyObject,
) -> NSApplicationTerminateReply {
    match APP.get() {
        Some(app) if !editors(app).is_empty() => {
            start(app, End::Quit);
            NSApplicationTerminateReply::TerminateCancel
        }
        _ => NSApplicationTerminateReply::TerminateNow,
    }
}
