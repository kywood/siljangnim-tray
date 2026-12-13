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
use tauri_plugin_opener::OpenerExt;

mod logic;

use logic::{
    badge_total, is_new_window_signal, navigation_decision, new_window_decision, parse_unread,
    should_notify, tray_tooltip, version_label, window_label, window_title, NavigationDecision,
    NewWindowDecision,
};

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

/// Small version label pinned to the window's bottom-left corner, so the
/// installed version is visible at a glance. Injected as a translucent,
/// click-through overlay on muse.ai pages only (sign-in pages stay
/// clean); `ensure` re-adds it if the SPA re-renders the body.
/// The version comes from Cargo.toml, so it can never drift from the
/// actual build. Label formatting: `logic.rs`.
fn version_script() -> String {
    const TEMPLATE: &str = r#"
(function () {
  if (window.__siljangnimVersion) return;
  window.__siljangnimVersion = true;
  var host = location.hostname.toLowerCase();
  if (host !== "muse.ai" && !host.endsWith(".muse.ai")) return;
  function ensure() {
    if (!document.body) return;
    if (document.getElementById("siljangnim-version")) return;
    var el = document.createElement("div");
    el.id = "siljangnim-version";
    el.textContent = "__VERSION_LABEL__";
    el.setAttribute("aria-hidden", "true");
    el.style.cssText =
      "position:fixed;left:8px;bottom:6px;z-index:2147483647;" +
      "pointer-events:none;font:10px/1.4 system-ui,sans-serif;" +
      "color:#888;opacity:.55;user-select:none;";
    document.body.appendChild(el);
  }
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", ensure);
  } else {
    ensure();
  }
  setInterval(ensure, 3000);
})();
"#;
    TEMPLATE.replace(
        "__VERSION_LABEL__",
        &version_label(env!("CARGO_PKG_VERSION")),
    )
}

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
        let _ = tray.set_tooltip(Some(tray_tooltip(unread)));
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

fn open_external(app: &AppHandle, url: &tauri::Url) {
    // Rust-side opener calls need no capability/scope grant (only the
    // plugin's IPC commands enforce scope). Log failures instead of
    // swallowing them, so a broken default-browser association is
    // diagnosable from the console.
    if let Err(err) = app.opener().open_url(url.as_str(), None::<&str>) {
        eprintln!("실장님: 외부 링크 열기 실패 ({url}): {err}");
    }
}

/// Navigation policy for every chat window: Muse and sign-in pages load
/// in-window; any other web/mail/phone link is handed to the OS default
/// browser/app and the in-window navigation is cancelled, so an external
/// link never replaces the Muse page. Decision logic: `logic.rs`.
fn handle_navigation(app: &AppHandle, url: &tauri::Url) -> bool {
    match navigation_decision(url.scheme(), url.host_str()) {
        NavigationDecision::AllowInWindow => true,
        NavigationDecision::OpenExternal => {
            open_external(app, url);
            false
        }
        NavigationDecision::Block => false,
    }
}

/// New-window policy (`target="_blank"` links and `window.open`).
/// Without a registered handler these requests were silently dropped,
/// so link cards in Muse web did nothing when clicked. External links
/// now open in the default browser; Muse links open as another app
/// chat window; sign-in popups get a real popup sharing the session.
/// Decision logic: `logic.rs`.
fn handle_new_window(
    app: &AppHandle,
    url: tauri::Url,
) -> tauri::webview::NewWindowResponse<tauri::Wry> {
    match new_window_decision(url.scheme(), url.host_str()) {
        NewWindowDecision::OpenChatWindow => {
            open_chat_window(app, url);
            tauri::webview::NewWindowResponse::Deny
        }
        NewWindowDecision::AllowPopup => tauri::webview::NewWindowResponse::Allow,
        NewWindowDecision::OpenExternal => {
            open_external(app, &url);
            tauri::webview::NewWindowResponse::Deny
        }
        NewWindowDecision::Block => tauri::webview::NewWindowResponse::Deny,
    }
}

/// Builder shared by the main window and extra chat windows, so link
/// handling, the watch script, and title handling stay identical.
fn chat_window_builder<'a>(
    app: &'a AppHandle,
    label: &str,
    title: String,
    url: tauri::Url,
    visible: bool,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let nav_app = app.clone();
    let new_window_app = app.clone();
    WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
        .title(title)
        .inner_size(420.0, 720.0)
        .min_inner_size(360.0, 520.0)
        .visible(visible)
        // Tauri's native drag-drop handler (on by default) intercepts OS
        // file drags on Windows before the page sees them, so HTML5
        // drag-and-drop uploads in Muse web (avatar image, chat
        // attachments) silently did nothing. Disabling it lets the page
        // receive dropped files like a normal browser. File-picker clicks
        // (`<input type="file">`) are WebView2-native and need no config.
        .disable_drag_drop_handler()
        .initialization_script(format!("{WATCH_SCRIPT}\n{}", version_script()))
        .on_document_title_changed(|window, title| handle_title_changed(&window, title))
        .on_navigation(move |url| handle_navigation(&nav_app, url))
        .on_new_window(move |url, _features| handle_new_window(&new_window_app, url))
}

/// Shared title-change handler for the main window and every extra window.
/// Records this window's unread estimate, then shows the maximum across all
/// windows on the tray badge so windows never fight over the count.
fn handle_title_changed(window: &tauri::WebviewWindow, title: String) {
    // Magic title set by the watch script on Ctrl+Shift+N: open a new
    // chat window instead of treating it as an unread-count update.
    if is_new_window_signal(&title) {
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
        badge_total(map.values())
    };
    let prev = UNREAD.swap(total, Ordering::SeqCst);
    let app = window.app_handle();
    update_tray(app, total);
    // Notify only on an increase while no window is on screen: the main
    // popup is hidden and no extra chat window is open.
    if should_notify(
        total,
        prev,
        WINDOW_VISIBLE.load(Ordering::SeqCst),
        EXTRA_WINDOWS.load(Ordering::SeqCst),
    ) {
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
    if let Ok(url) = MUSE_URL.parse() {
        open_chat_window(app, url);
    }
}

fn open_chat_window(app: &AppHandle, url: tauri::Url) {
    let id = NEXT_WINDOW_ID.fetch_add(1, Ordering::SeqCst);
    let label = window_label(id);
    let window = chat_window_builder(app, &label, window_title(id), url, true).build();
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
                    badge_total(map.values())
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
        // The opener plugin injects a JS click handler by default that
        // cancels every `target="_blank"` (or Ctrl/Shift) link click and
        // calls `plugin:opener|open_url` over IPC. The remote Muse page
        // has no opener capability (deliberately: it must not get IPC
        // access), so that call is denied and the click silently does
        // nothing — `on_new_window` never even fires. Turning the
        // injected handler off lets WebView2 raise the native
        // new-window/navigation requests our Rust handlers route to the
        // default browser. Rust-side `open_url` needs no grant.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();

            // --- Main popup window (hidden until tray click) ---
            let url: tauri::Url = MUSE_URL.parse().expect("valid Muse URL");
            let window =
                chat_window_builder(&handle, WINDOW_LABEL, "실장님".to_string(), url, false)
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

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running muse-tray");
}
