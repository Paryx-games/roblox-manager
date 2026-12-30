//! The tray icon that stands in for the window when RM starts minimised. It is
//! removed as soon as the window is shown, so RM otherwise behaves as usual.
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager,
};

const ID: &str = "rm-hidden";

/// Start answering requests to show RM. Call this before building the window,
/// which takes long enough for a second copy to be opened in the meantime.
pub fn listen(app: &AppHandle) -> Result<Arc<AtomicBool>, String> {
    let requested = Arc::new(AtomicBool::new(false));
    let seen = requested.clone();
    let show_app = app.clone();
    // without this, opening RM again would start a second copy beside the hidden one
    ram_core::process::listen_for_show_requests(move || {
        seen.store(true, Ordering::SeqCst);
        let app = show_app.clone();
        let _ = show_app.run_on_main_thread(move || show_main_window(&app));
    })
    .map_err(|error| error.to_string())?;
    Ok(requested)
}

/// Add the tray icon, unless RM was already asked to show itself.
pub fn start_hidden(app: &AppHandle, requested: &AtomicBool) -> Result<(), String> {
    build(app).map_err(|error| error.to_string())?;
    if requested.load(Ordering::SeqCst) {
        show_main_window(app);
    }
    Ok(())
}

fn build(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open Roblox Manager", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip("Roblox Manager")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main_window(app),
            // closing the window takes the normal exit path, unlike `app.exit`
            "quit" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.close();
                }
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    let _ = app.remove_tray_by_id(ID);
}
