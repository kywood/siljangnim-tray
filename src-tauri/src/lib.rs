use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};

use tauri::{
    image::Image,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

const MUSE_URL: &str = "https://muse.ai";
const TRAY_ID: &str = "main-tray";
const WINDOW_LABEL: &str = "main";

static UNREAD: AtomicU32 = AtomicU32::new(0);
static WINDOW_VISIBLE: AtomicBool = AtomicBool::new(false);
/// Number of extra chat windows currently open (main window excluded).
static EXTRA_WINDOWS: AtomicU32 = AtomicU32::new(0);
/// Monotonic counter for unique extra-window labels (`chat-1`, `chat-2`, ...).
static NEXT_WINDOW_ID: AtomicU32 = AtomicU32::new(1);
/// Per-window unread estimates, keyed by window label. The tray badge shows
/// the maximum across windows (not the sum), because every window shows the
/// same account and would otherwise double-count the same unread items.
fn unread_by_window() -> &'static Mutex<HashMap<String, u32>> {
    static MAP: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();
    MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Injected into the Muse web page.
///
/// Muse does not expose a public "unread count" API to embedded webviews,
/// so this script *estimates* new activity:
///   1. It watches the DOM for badge-like elements with a numeric label.
///   2. It intercepts the page's Notification constructor, if the page uses it.
/// When an estimate changes it rewrites `document.title` to `(n) <title>`,
/// which the Rust side observes via `on_document_title_changed`.
/// This is a heuristic — see README "알림 감지의 한계".
const WATCH_SCRIPT: &str = r#"
(function () {
  if (window.__museTrayWatch) return;
  window.__museTrayWatch = true;

  var baseTitle = document.title.replace(/^\(\d+\)\s*/, "");
  var lastCount = 0;

  function setTitle(count) {
    var clean = document.title.replace(/^\(\d+\)\s*/, "");
    if (clean && clean !== "__SILJANGNIM_NEW_WINDOW__") baseTitle = clean;
    var next = count > 0 ? "(" + count + ") " + baseTitle : baseTitle;
    if (document.title !== next) document.title = next;
  }

  function estimateUnread() {
    var total = 0;
    var seen = new Set();
    var nodes = document.querySelectorAll(
      '[class*="badge" i], [class*="unread" i], [aria-label*="unread" i], [aria-label*="새 메시지"]'
    );
    nodes.forEach(function (el) {
      if (seen.has(el)) return;
      seen.add(el);
      var text = (el.textContent || "").trim();
      var m = text.match(/^(\d{1,3})\+?$/);
      if (m) total += parseInt(m[1], 10);
    });
    return total;
  }

  function poll() {
    var count = estimateUnread();
    if (count !== lastCount) {
      lastCount = count;
      setTitle(count);
    }
  }

  // If the page itself raises a Notification, surface it as unread=last+1
  // until the DOM estimate catches up / clears.
  try {
    var OrigNotification = window.Notification;
    if (OrigNotification) {
      var Wrapped = function (title, options) {
        lastCount += 1;
        setTitle(lastCount);
        return new OrigNotification(title, options);
      };
      Wrapped.permission = OrigNotification.permission;
      Wrapped.requestPermission = OrigNotification.requestPermission.bind(OrigNotification);
      window.Notification = Wrapped;
    }
  } catch (e) { /* ignore */ }

  // Ctrl+Shift+N inside the window asks the Rust side to open a new chat
  // window. The page has no Tauri IPC access, so the request is signalled
  // through a magic document.title the Rust title handler recognises,
  // then the real title is restored right away.
  document.addEventListener("keydown", function (e) {
    if (e.ctrlKey && e.shiftKey && (e.key === "N" || e.key === "n")) {
      e.preventDefault();
      e.stopPropagation();
      var prev = document.title;
      document.title = "__SILJANGNIM_NEW_WINDOW__";
      setTimeout(function () {
        document.title = prev;
        setTitle(lastCount);
      }, 50);
    }
  }, true);

  setInterval(poll, 3000);
  poll();
})();
"#;

fn tray_icon(unread: u32) -> Image<'static> {
    if unread > 0 {
        Image::from_bytes(include_bytes!("../icons/tray-badge.png"))
            .expect("tray-badge.png must be a valid PNG")
    } else {
        Image::from_bytes(include_bytes!("../icons/tray.png"))
            .expect("tray.png must be a valid PNG")
    }
}

fn update_tray(app: &AppHandle, unread: u32) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_icon(Some(tray_icon(unread)));
        let tooltip = if unread > 0 {
            format!("실장님 — 새 알림 {unread}개")
        } else {
            "실장님".to_string()
        };
        let _ = tray.set_tooltip(Some(tooltip));
    }
}

fn toggle_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
        if WINDOW_VISIBLE.load(Ordering::SeqCst) {
            let _ = window.hide();
            WINDOW_VISIBLE.store(false, Ordering::SeqCst);
        } else {
            let _ = window.show();
            let _ = window.set_focus();
            WINDOW_VISIBLE.store(true, Ordering::SeqCst);
            // Opening the window counts as "seen" for the badge.
            if let Ok(mut map) = unread_by_window().lock() {
                map.clear();
            }
            UNREAD.store(0, Ordering::SeqCst);
            update_tray(app, 0);
        }
    }
}

fn show_window(app: &AppHandle) {
    if !WINDOW_VISIBLE.load(Ordering::SeqCst) {
        toggle_window(app);
    } else if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
        let _ = window.set_focus();
    }
}

/// Parse a leading `(n)` unread marker the watch script puts in the title.
fn parse_unread(title: &str) -> Option<u32> {
    let title = title.trim_start();
    let rest = title.strip_prefix('(')?;
    let end = rest.find(')')?;
    rest[..end].trim().parse::<u32>().ok()
}

/// Shared title-change handler for the main window and every extra window.
/// Records this window's unread estimate, then shows the maximum across all
/// windows on the tray badge so windows never fight over the count.
fn handle_title_changed(window: &tauri::WebviewWindow, title: String) {
    // Magic title set by the watch script on Ctrl+Shift+N: open a new
    // chat window instead of treating it as an unread-count update.
    if title.trim() == "__SILJANGNIM_NEW_WINDOW__" {
        open_new_window(window.app_handle());
        return;
    }
    let unread = parse_unread(&title).unwrap_or(0);
    let total = {
        let mut map = match unread_by_window().lock() {
            Ok(map) => map,
            Err(_) => return,
        };
        map.insert(window.label().to_string(), unread);
        map.values().copied().max().unwrap_or(0)
    };
    let prev = UNREAD.swap(total, Ordering::SeqCst);
    let app = window.app_handle();
    update_tray(app, total);
    // Notify only on an increase while no window is on screen: the main
    // popup is hidden and no extra chat window is open.
    if total > prev
        && !WINDOW_VISIBLE.load(Ordering::SeqCst)
        && EXTRA_WINDOWS.load(Ordering::SeqCst) == 0
    {
        let _ = app
            .notification()
            .builder()
            .title("실장님 — 새 알림")
            .body(format!("읽지 않은 알림이 {total}개 있어요."))
            .show();
    }
}

/// Open an additional chat window. Each window gets a unique label, loads
/// Muse web with the same watch script as the main window, and closes
/// independently (unlike the main window, it does not hide to the tray).
fn open_new_window(app: &AppHandle) {
    let id = NEXT_WINDOW_ID.fetch_add(1, Ordering::SeqCst);
    let label = format!("chat-{id}");
    let url: tauri::Url = match MUSE_URL.parse() {
        Ok(url) => url,
        Err(_) => return,
    };
    let window = WebviewWindowBuilder::new(app, &label, WebviewUrl::External(url))
        .title(format!("실장님 {id}"))
        .inner_size(420.0, 720.0)
        .min_inner_size(360.0, 520.0)
        .visible(true)
        .initialization_script(WATCH_SCRIPT)
        .on_document_title_changed(|window, title| handle_title_changed(&window, title))
        .build();
    if let Ok(window) = window {
        EXTRA_WINDOWS.fetch_add(1, Ordering::SeqCst);
        let _ = window.set_focus();
        // When this window closes, drop its unread estimate and recompute
        // the badge from the remaining windows.
        let app = app.clone();
        window.on_window_event(move |event| {
            if let WindowEvent::Destroyed = event {
                EXTRA_WINDOWS.fetch_sub(1, Ordering::SeqCst);
                let total = {
                    let mut map = match unread_by_window().lock() {
                        Ok(map) => map,
                        Err(_) => return,
                    };
                    map.remove(&label);
                    map.values().copied().max().unwrap_or(0)
                };
                UNREAD.store(total, Ordering::SeqCst);
                update_tray(&app, total);
            }
        });
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let handle = app.handle().clone();

            // --- Main popup window (hidden until tray click) ---
            let url: tauri::Url = MUSE_URL.parse().expect("valid Muse URL");
            let window = WebviewWindowBuilder::new(app, WINDOW_LABEL, WebviewUrl::External(url))
                .title("실장님")
                .inner_size(420.0, 720.0)
                .min_inner_size(360.0, 520.0)
                .visible(false)
                .initialization_script(WATCH_SCRIPT)
                .on_document_title_changed(|window, title| {
                    handle_title_changed(&window, title)
                })
                .build()?;

            // Close button hides to tray instead of quitting.
            let window_clone = window.clone();
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window_clone.hide();
                    WINDOW_VISIBLE.store(false, Ordering::SeqCst);
                }
            });

            // --- Tray icon + right-click menu ---
            let open_item = MenuItem::with_id(app, "open", "열기", true, None::<&str>)?;
            let new_window_item =
                MenuItem::with_id(app, "new-window", "새 창 열기", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &new_window_item, &quit_item])?;

            TrayIconBuilder::with_id(TRAY_ID)
                .icon(tray_icon(0))
                .tooltip("실장님")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_window(app),
                    "new-window" => open_new_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        toggle_window(tray.app_handle());
                    }
                })
                .build(app)?;

            let _ = handle;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running muse-tray");
}
