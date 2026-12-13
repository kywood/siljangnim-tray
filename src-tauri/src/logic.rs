//! Pure decision logic for the tray app, kept free of Tauri types so it
//! can be unit-tested with `cargo test` (see the `tests` module below).
//! `lib.rs` only wires these decisions to windows, the tray, and the OS.

/// Magic document title the watch script sets on Ctrl+Shift+N to ask the
/// Rust side for a new chat window (the page has no Tauri IPC access).
pub const NEW_WINDOW_SIGNAL: &str = "__SILJANGNIM_NEW_WINDOW__";

/// Parse a leading `(n)` unread marker the watch script puts in the title.
pub fn parse_unread(title: &str) -> Option<u32> {
    let title = title.trim_start();
    let rest = title.strip_prefix('(')?;
    let end = rest.find(')')?;
    rest[..end].trim().parse::<u32>().ok()
}

/// True when the title is the watch script's new-window signal.
pub fn is_new_window_signal(title: &str) -> bool {
    title.trim() == NEW_WINDOW_SIGNAL
}

/// True for muse.ai and its subdomains: these stay inside the app.
/// Lookalike hosts (`evilmuse.ai`, `muse.ai.evil.com`) do not match.
pub fn is_muse_host(host: Option<&str>) -> bool {
    match host {
        Some(host) => {
            let host = host.to_ascii_lowercase();
            host == "muse.ai" || host.ends_with(".muse.ai")
        }
        None => false,
    }
}

/// Sign-in providers Muse web redirects or pops up to. These must stay
/// inside the webview, or the session cookie would land in the default
/// browser instead of the app and sign-in would never stick.
pub fn is_auth_host(host: Option<&str>) -> bool {
    let host = match host {
        Some(host) => host.to_ascii_lowercase(),
        None => return false,
    };
    matches!(
        host.as_str(),
        "accounts.google.com" | "appleid.apple.com" | "login.microsoftonline.com"
    ) || ["meta.com", "facebook.com", "instagram.com"]
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
}

/// What to do with a same-tab navigation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationDecision {
    /// Load inside the app window (Muse, sign-in, internal schemes).
    AllowInWindow,
    /// Hand to the OS default browser/app and cancel the navigation.
    OpenExternal,
    /// Cancel without opening anything (arbitrary protocol handlers).
    Block,
}

pub fn navigation_decision(scheme: &str, host: Option<&str>) -> NavigationDecision {
    match scheme {
        "http" | "https" => {
            if is_muse_host(host) || is_auth_host(host) {
                NavigationDecision::AllowInWindow
            } else {
                NavigationDecision::OpenExternal
            }
        }
        "mailto" | "tel" => NavigationDecision::OpenExternal,
        // Internal webview schemes the page itself relies on.
        "about" | "data" | "blob" | "tauri" => NavigationDecision::AllowInWindow,
        // Block arbitrary protocol handlers a page might try to trigger.
        _ => NavigationDecision::Block,
    }
}

/// What to do with a new-window request (`target="_blank"`, `window.open`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewWindowDecision {
    /// Open as another app chat window (Muse links).
    OpenChatWindow,
    /// Allow a real popup sharing the session (sign-in popups).
    AllowPopup,
    /// Hand to the OS default browser/app and deny the popup.
    OpenExternal,
    /// Deny without opening anything.
    Block,
}

pub fn new_window_decision(scheme: &str, host: Option<&str>) -> NewWindowDecision {
    if is_muse_host(host) {
        NewWindowDecision::OpenChatWindow
    } else if is_auth_host(host) || matches!(scheme, "about" | "data" | "blob") {
        // OAuth popups (and the about:blank-then-navigate pattern they
        // use) need a real popup window sharing this webview's session.
        NewWindowDecision::AllowPopup
    } else if matches!(scheme, "http" | "https" | "mailto" | "tel") {
        NewWindowDecision::OpenExternal
    } else {
        NewWindowDecision::Block
    }
}

/// Tray badge count from per-window unread estimates: the maximum, not
/// the sum, because every window shows the same account and would
/// otherwise double-count the same unread items.
pub fn badge_total<'a>(per_window: impl IntoIterator<Item = &'a u32>) -> u32 {
    per_window.into_iter().copied().max().unwrap_or(0)
}

/// Whether to raise a Windows toast: only on an increase while no window
/// is on screen (main popup hidden and no extra chat window open).
pub fn should_notify(total: u32, prev: u32, main_visible: bool, extra_windows: u32) -> bool {
    total > prev && !main_visible && extra_windows == 0
}

/// Unique label for an extra chat window (`chat-1`, `chat-2`, ...).
pub fn window_label(id: u32) -> String {
    format!("chat-{id}")
}

/// Title for an extra chat window (`실장님 1`, `실장님 2`, ...).
pub fn window_title(id: u32) -> String {
    format!("실장님 {id}")
}

/// Version label shown in the window's bottom-left corner (`v0.1.2`).
pub fn version_label(version: &str) -> String {
    format!("v{version}")
}

/// Tray tooltip for a given unread count.
pub fn tray_tooltip(unread: u32) -> String {
    if unread > 0 {
        format!("실장님 — 새 알림 {unread}개")
    } else {
        "실장님".to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_unread_reads_leading_marker() {
        assert_eq!(parse_unread("(3) Muse"), Some(3));
        assert_eq!(parse_unread("(0) Muse"), Some(0));
        assert_eq!(parse_unread("(12) 실장님"), Some(12));
        assert_eq!(parse_unread("  (7) Muse"), Some(7));
        assert_eq!(parse_unread("( 5 ) Muse"), Some(5));
    }

    #[test]
    fn parse_unread_rejects_non_markers() {
        assert_eq!(parse_unread("Muse"), None);
        assert_eq!(parse_unread(""), None);
        assert_eq!(parse_unread("(abc) Muse"), None);
        assert_eq!(parse_unread("((3)) Muse"), None);
        assert_eq!(parse_unread("Muse (3)"), None);
        assert_eq!(parse_unread("(-1) Muse"), None);
        // Overflow must not wrap or panic.
        assert_eq!(parse_unread("(99999999999) Muse"), None);
    }

    #[test]
    fn new_window_signal_is_exact() {
        assert!(is_new_window_signal("__SILJANGNIM_NEW_WINDOW__"));
        assert!(is_new_window_signal("  __SILJANGNIM_NEW_WINDOW__  "));
        assert!(!is_new_window_signal("(1) __SILJANGNIM_NEW_WINDOW__"));
        assert!(!is_new_window_signal("Muse"));
    }

    #[test]
    fn muse_host_matches_domain_and_subdomains_only() {
        assert!(is_muse_host(Some("muse.ai")));
        assert!(is_muse_host(Some("app.muse.ai")));
        assert!(is_muse_host(Some("MUSE.AI")));
        assert!(!is_muse_host(Some("evilmuse.ai")));
        assert!(!is_muse_host(Some("muse.ai.evil.com")));
        assert!(!is_muse_host(Some("example.com")));
        assert!(!is_muse_host(None));
    }

    #[test]
    fn auth_host_matches_sign_in_providers_only() {
        assert!(is_auth_host(Some("accounts.google.com")));
        assert!(is_auth_host(Some("appleid.apple.com")));
        assert!(is_auth_host(Some("login.microsoftonline.com")));
        assert!(is_auth_host(Some("meta.com")));
        assert!(is_auth_host(Some("www.facebook.com")));
        assert!(is_auth_host(Some("www.instagram.com")));
        assert!(!is_auth_host(Some("google.com")));
        assert!(!is_auth_host(Some("evilfacebook.com")));
        assert!(!is_auth_host(Some("facebook.com.evil.com")));
        assert!(!is_auth_host(None));
    }

    #[test]
    fn navigation_keeps_muse_and_auth_in_window() {
        assert_eq!(
            navigation_decision("https", Some("muse.ai")),
            NavigationDecision::AllowInWindow
        );
        assert_eq!(
            navigation_decision("https", Some("accounts.google.com")),
            NavigationDecision::AllowInWindow
        );
        assert_eq!(
            navigation_decision("about", None),
            NavigationDecision::AllowInWindow
        );
        assert_eq!(
            navigation_decision("blob", None),
            NavigationDecision::AllowInWindow
        );
    }

    #[test]
    fn navigation_sends_external_links_out() {
        assert_eq!(
            navigation_decision("https", Some("example.com")),
            NavigationDecision::OpenExternal
        );
        assert_eq!(
            navigation_decision("http", Some("example.com")),
            NavigationDecision::OpenExternal
        );
        assert_eq!(
            navigation_decision("mailto", None),
            NavigationDecision::OpenExternal
        );
        assert_eq!(
            navigation_decision("tel", None),
            NavigationDecision::OpenExternal
        );
    }

    #[test]
    fn navigation_blocks_arbitrary_schemes() {
        for scheme in ["javascript", "file", "chrome", "ms-settings", ""] {
            assert_eq!(
                navigation_decision(scheme, Some("example.com")),
                NavigationDecision::Block,
                "scheme {scheme:?} must be blocked"
            );
        }
    }

    #[test]
    fn new_window_opens_muse_as_chat_window() {
        assert_eq!(
            new_window_decision("https", Some("muse.ai")),
            NewWindowDecision::OpenChatWindow
        );
        assert_eq!(
            new_window_decision("https", Some("app.muse.ai")),
            NewWindowDecision::OpenChatWindow
        );
    }

    #[test]
    fn new_window_allows_sign_in_popups() {
        assert_eq!(
            new_window_decision("https", Some("accounts.google.com")),
            NewWindowDecision::AllowPopup
        );
        assert_eq!(
            new_window_decision("about", None),
            NewWindowDecision::AllowPopup
        );
    }

    #[test]
    fn new_window_sends_external_links_out_and_blocks_rest() {
        assert_eq!(
            new_window_decision("https", Some("www.mangomarket.ai.kr")),
            NewWindowDecision::OpenExternal
        );
        assert_eq!(
            new_window_decision("mailto", None),
            NewWindowDecision::OpenExternal
        );
        assert_eq!(
            new_window_decision("javascript", None),
            NewWindowDecision::Block
        );
        assert_eq!(
            new_window_decision("file", None),
            NewWindowDecision::Block
        );
    }

    #[test]
    fn badge_is_max_not_sum() {
        assert_eq!(badge_total([] as [&u32; 0]), 0);
        assert_eq!(badge_total([&0]), 0);
        assert_eq!(badge_total([&2, &5, &3]), 5);
        assert_eq!(badge_total([&4, &4]), 4);
    }

    #[test]
    fn notify_only_on_increase_while_hidden() {
        assert!(should_notify(3, 2, false, 0));
        // No increase.
        assert!(!should_notify(2, 2, false, 0));
        assert!(!should_notify(1, 2, false, 0));
        // Main window on screen.
        assert!(!should_notify(3, 2, true, 0));
        // An extra chat window is open.
        assert!(!should_notify(3, 2, false, 1));
    }

    #[test]
    fn window_label_and_title_are_numbered() {
        assert_eq!(window_label(1), "chat-1");
        assert_eq!(window_label(12), "chat-12");
        assert_eq!(window_title(1), "실장님 1");
        assert_eq!(window_title(2), "실장님 2");
    }

    #[test]
    fn version_label_prefixes_v() {
        assert_eq!(version_label("0.1.2"), "v0.1.2");
        assert_eq!(version_label("1.0.0"), "v1.0.0");
    }

    #[test]
    fn tray_tooltip_shows_count_only_when_unread() {
        assert_eq!(tray_tooltip(0), "실장님");
        assert_eq!(tray_tooltip(3), "실장님 — 새 알림 3개");
    }
}
