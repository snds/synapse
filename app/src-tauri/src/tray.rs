//! The tray (tray design, approved 2026-11-28; G1, G2, D1, D4). The app draws the menu-bar icon
//! and its popover; the main window stays hidden until you ask for it (from the popover, a
//! notification, or a link). Closing the window hides it again: the app keeps running in the tray.
//! While the app's tray is up it holds the tray lock, and the service's own text menu steps aside,
//! so there is one icon (`sy_service::tray_owner`).

use std::sync::Mutex;

use serde::Deserialize;
use sy_service::status::Level;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Rect, WebviewWindow};

/// The popover's window, from tauri.conf.json.
pub const POPOVER: &str = "tray";
/// The tray icon's id.
const ICON: &str = "sy";
/// The event the window navigates on (app/src/lib/tray.ts).
pub const OPEN_EVENT: &str = "sy:tray-open";

/// The tray lock, kept for as long as the app runs (D4).
static HELD: Mutex<Option<std::fs::File>> = Mutex::new(None);

/// The icon for what the popover says: a waiting thing outranks the checks' level, so the icon
/// and the popover never disagree.
pub fn level_for(level: &str, dot: Option<&str>) -> Level {
    match (level, dot) {
        ("unreachable", _) => Level::Unreachable,
        ("locked", _) => Level::Locked,
        (_, Some("urgent")) | ("critical", _) => Level::Critical,
        (_, Some("review")) | ("warnings", _) => Level::Warnings,
        _ => Level::Good,
    }
}

fn image(level: Level) -> Image<'static> {
    let size = sy_service::icon::SIZE;
    Image::new_owned(sy_service::icon::rgba(level), size, size)
}

/// Where the popover goes: centred under the icon, or above it when the icon sits at the bottom of
/// the screen (the Windows taskbar). Physical pixels throughout.
pub fn place(icon: (f64, f64, f64, f64), popover: (f64, f64), screen_height: f64) -> (f64, f64) {
    let (x, y, w, h) = icon;
    let (pw, ph) = popover;
    let left = (x + w / 2.0 - pw / 2.0).max(0.0);
    let top = if y > screen_height / 2.0 {
        (y - ph - 4.0).max(0.0)
    } else {
        y + h + 4.0
    };
    (left, top)
}

fn show_popover(app: &AppHandle, rect: Rect) {
    let Some(w) = app.get_webview_window(POPOVER) else {
        return;
    };
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
        return;
    }
    let scale = w.scale_factor().unwrap_or(1.0);
    let pos = rect.position.to_physical::<f64>(scale);
    let size = rect.size.to_physical::<f64>(scale);
    let popover = w
        .outer_size()
        .map(|s| (f64::from(s.width), f64::from(s.height)))
        .unwrap_or((360.0 * scale, 480.0 * scale));
    let screen = w
        .current_monitor()
        .ok()
        .flatten()
        .map_or(f64::MAX, |m| f64::from(m.size().height));
    let (x, y) = place((pos.x, pos.y, size.width, size.height), popover, screen);
    let _ = w.set_position(PhysicalPosition::new(x, y));
    let _ = w.show();
    let _ = w.set_focus();
}

/// Shows the main window, and on the Mac gives the app its Dock icon while the window is up.
pub fn show_main(app: &AppHandle) -> Option<WebviewWindow> {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(p) = app.get_webview_window(POPOVER) {
        let _ = p.hide();
    }
    let w = app.get_webview_window("main")?;
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
    Some(w)
}

/// Hides the main window; the app stays in the tray, with no Dock icon on the Mac.
pub fn hide_main(w: &tauri::Window) {
    let _ = w.hide();
    #[cfg(target_os = "macos")]
    let _ = w
        .app_handle()
        .set_activation_policy(tauri::ActivationPolicy::Accessory);
}

/// Makes the icon and takes the tray from the service. A failure leaves the service's menu up.
pub fn start(app: &AppHandle, name: &str) -> tauri::Result<()> {
    if let Some(data) = sy_service::settings::data_dir() {
        match sy_service::tray_owner::hold(&data) {
            Ok(Some(f)) => {
                if let Ok(mut held) = HELD.lock() {
                    *held = Some(f);
                }
            }
            Ok(None) => eprintln!("tray: another copy holds it"),
            Err(e) => eprintln!("tray: {e}"),
        }
    }
    // The right-click menu: the two things that work even when the popover can't load.
    let open = MenuItem::with_id(app, "tray-open", format!("Open {name}"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "tray-quit", format!("Quit {name}"), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;
    let builder = TrayIconBuilder::with_id(ICON);
    let builder = if sy_service::icon::template(Level::Good) {
        builder.icon_templated(image(Level::Good))
    } else {
        builder.icon(image(Level::Good))
    };
    builder
        .tooltip(name)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "tray-open" => {
                show_main(app);
            }
            "tray-quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = e
            {
                show_popover(tray.app_handle(), rect);
            }
        })
        .build(app)?;
    // The popover closes when you click elsewhere, as a menu does.
    if let Some(p) = app.get_webview_window(POPOVER) {
        let hide = p.clone();
        p.on_window_event(move |e| {
            if let tauri::WindowEvent::Focused(false) = e {
                let _ = hide.hide();
            }
        });
    }
    Ok(())
}

/// Where a tray row opens the window.
#[derive(Debug, Default, Deserialize)]
pub struct OpenAt {
    to: Option<String>,
    #[serde(default)]
    search: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    ask: bool,
}

/// Opens the main window, at a place or with the "Ask first" layer, and closes the popover.
#[tauri::command]
pub fn tray_open(
    app: AppHandle,
    to: Option<String>,
    search: Option<serde_json::Map<String, serde_json::Value>>,
    ask: Option<bool>,
) {
    let at = OpenAt {
        to,
        search: search.unwrap_or_default(),
        ask: ask.unwrap_or(false),
    };
    show_main(&app);
    if at.ask {
        let _ = app.emit(crate::approvals::OPEN_EVENT, ());
    } else if let Some(to) = at.to.filter(|t| t.starts_with('/')) {
        let _ = app.emit(
            OPEN_EVENT,
            serde_json::json!({"to": to, "search": at.search}),
        );
    }
}

/// Closes the popover.
#[tauri::command]
pub fn tray_hide(app: AppHandle) {
    if let Some(p) = app.get_webview_window(POPOVER) {
        let _ = p.hide();
    }
}

/// Quits the app. The service keeps running; its own menu comes back (D4).
#[tauri::command]
pub fn tray_quit(app: AppHandle) {
    app.exit(0);
}

/// Sets the icon to match what the popover says, and the tooltip to say it in words (board Icon:
/// the tooltip always says it, so the mark never has to).
#[tauri::command]
pub fn tray_icon(app: AppHandle, level: String, dot: Option<String>, words: Option<String>) {
    if let Some(t) = app.tray_by_id(ICON) {
        let level = level_for(&level, dot.as_deref());
        // One call sets the icon and its template flag, so the Mac never draws it twice.
        let _ = if sy_service::icon::template(level) {
            t.set_icon_templated(Some(image(level)))
        } else {
            t.set_icon(Some(image(level)))
        };
        if let Some(words) = words {
            let _ = t.set_tooltip(Some(words));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_popover_sits_under_a_menu_bar_icon_and_above_a_taskbar_one() {
        // A 22 px icon at the top of a 1800 px screen: under it, centred.
        assert_eq!(
            place((1000.0, 0.0, 44.0, 44.0), (720.0, 960.0), 1800.0),
            (662.0, 48.0)
        );
        // At the bottom (the Windows taskbar): above it.
        assert_eq!(
            place((1000.0, 1750.0, 40.0, 40.0), (720.0, 960.0), 1800.0),
            (660.0, 786.0)
        );
        // Never off the left edge.
        assert_eq!(
            place((10.0, 0.0, 40.0, 40.0), (720.0, 960.0), 1800.0).0,
            0.0
        );
    }

    #[test]
    fn something_waiting_outranks_the_checks_on_the_icon() {
        assert_eq!(level_for("good", Some("urgent")), Level::Critical);
        assert_eq!(level_for("good", Some("review")), Level::Warnings);
        assert_eq!(level_for("critical", None), Level::Critical);
        assert_eq!(level_for("good", None), Level::Good);
        assert_eq!(level_for("unreachable", Some("urgent")), Level::Unreachable);
    }
}
