//! What stays in the library, and for how long.

use tauri::{AppHandle, Emitter, Manager};

use crate::{
    capture, editor,
    library::{self, LibraryError, Record},
    pins, settings, thumbnails,
};

const CHANGED_EVENT: &str = "history-changed";
const DAY: i64 = 24 * 60 * 60 * 1000;

fn is_in_use(app: &AppHandle, id: i64) -> bool {
    thumbnails::shows(app, id)
        || pins::shows(app, id)
        || app
            .get_webview_window(&format!("{}{id}", editor::LABEL))
            .is_some()
}

/// Deletes a capture that history does not keep, once nothing shows it.
pub fn release(app: &AppHandle, id: i64) {
    if is_in_use(app, id) {
        return;
    }
    let released = library::with(app, |library| match library.find(id) {
        Ok(record) if !record.kept => library.delete(id),
        Ok(_) | Err(LibraryError::Gone) => Ok(()),
        Err(error) => Err(error),
    });
    report(released);
}

/// Deletes captures that are older than the limit.
pub fn delete_old(app: &AppHandle) {
    let Some(days) = settings::current(app).history_days else {
        return;
    };
    let limit = capture::now() - i64::from(days) * DAY;
    delete_unused(app, |library| library.added_before(limit));
}

/// Captures without history belong to a thumbnail, a pin, or an editor. After a
/// restart none of them is left.
pub fn delete_leftovers(app: &AppHandle) {
    delete_unused(app, |library| library.not_kept());
}

/// One capture that cannot be deleted does not stop the others. The next run
/// tries it again.
fn delete_unused(
    app: &AppHandle,
    find: impl FnOnce(&library::Library) -> Result<Vec<i64>, LibraryError>,
) {
    let ids = match library::with(app, find) {
        Ok(ids) => ids,
        Err(error) => return eprintln!("could not look for old captures: {error}"),
    };
    for id in ids {
        if !is_in_use(app, id) {
            report(library::with(app, |library| library.delete(id)));
        }
    }
    changed(app);
}

fn report(deleted: Result<(), String>) {
    if let Err(error) = deleted {
        eprintln!("could not delete a capture: {error}");
    }
}

/// Tells the list to load again.
pub fn changed(app: &AppHandle) {
    if let Err(error) = app.emit(CHANGED_EVENT, ()) {
        eprintln!("could not update the history: {error}");
    }
}

/// From newest to oldest.
#[tauri::command(async)]
pub fn list_captures(app: AppHandle) -> Result<Vec<Record>, String> {
    library::with(&app, |library| library.list())
}

/// Deletes the original too, and closes everything that shows the capture.
#[tauri::command(async)]
pub fn delete_capture(app: AppHandle, id: i64) -> Result<(), String> {
    delete(&app, id)?;
    changed(&app);
    Ok(())
}

#[tauri::command(async)]
pub fn delete_all_captures(app: AppHandle) -> Result<(), String> {
    for record in list_captures(app.clone())? {
        delete(&app, record.id)?;
    }
    changed(&app);
    Ok(())
}

fn delete(app: &AppHandle, id: i64) -> Result<(), String> {
    library::with(app, |library| library.delete(id))?;
    thumbnails::forget(app, id);
    pins::forget(app, id);
    if let Some(window) = app.get_webview_window(&format!("{}{id}", editor::LABEL)) {
        window.destroy().map_err(|e| e.to_string())?;
    }
    Ok(())
}
