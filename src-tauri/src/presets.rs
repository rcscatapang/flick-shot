//! Puts a new capture on a background without opening the editor.

use std::{
    collections::HashMap,
    sync::{
        mpsc::{self, Sender},
        Mutex, MutexGuard, PoisonError,
    },
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{settings::Preset, thumbnails};

const APPLY_EVENT: &str = "apply-preset";
/// Long enough for a 6K capture on a slow Mac.
const PATIENCE: Duration = Duration::from_secs(15);

type Problem = Option<String>;

/// Who waits for which capture.
#[derive(Default)]
pub struct Pending(Mutex<HashMap<i64, Sender<Problem>>>);

impl Pending {
    fn lock(&self) -> MutexGuard<'_, HashMap<i64, Sender<Problem>>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, Serialize)]
struct Apply<'a> {
    id: i64,
    preset: &'a Preset,
}

/// Only a page can draw a background, so this asks the one that is always there
/// and waits until it has saved the edit. Returns what went wrong, if anything.
/// Do not call it on the main thread.
pub fn apply(app: &AppHandle, id: i64, preset: &Preset) -> Problem {
    let (sender, answer) = mpsc::channel();
    let pending = app.state::<Pending>();
    pending.lock().insert(id, sender);
    let sent = app.emit_to(thumbnails::LABEL, APPLY_EVENT, Apply { id, preset });
    let problem = match sent {
        Err(error) => Some(error.to_string()),
        Ok(()) => answer
            .recv_timeout(PATIENCE)
            .unwrap_or_else(|_| Some("The background took too long.".to_owned())),
    };
    pending.lock().remove(&id);
    problem
}

#[tauri::command]
pub fn preset_applied(app: AppHandle, id: i64, problem: Problem) {
    if let Some(waiting) = app.state::<Pending>().lock().remove(&id) {
        // Nobody waits any more if this took too long.
        let _ = waiting.send(problem);
    }
}
