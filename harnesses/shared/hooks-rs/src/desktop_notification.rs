//! Desktop notification construction and detached delivery for Claude hooks.

use serde_json::Value;

pub const DESKTOP_NOTIFY_PASS: &str = "desktop-notify: notification handled";
pub const DESKTOP_NOTIFY_STOP_PASS: &str = "desktop-notify-stop: response notification checked";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notification {
    pub title: String,
    pub body: String,
}

/// Build a notification for Claude Notification events, preserving the JS hook defaults.
pub fn notification_for_claude(event: &Value) -> Option<Notification> {
    if event.get("hook_event_name")?.as_str()? != "Notification" {
        return None;
    }
    let body = event.get("message")?.as_str()?;
    if body.trim().is_empty() {
        return None;
    }
    let title = event
        .get("title")
        .and_then(Value::as_str)
        .filter(|title| !title.trim().is_empty())
        .unwrap_or("Claude Code");
    Some(Notification {
        title: title.to_owned(),
        body: body.to_owned(),
    })
}

/// Completion hooks notify only when the main assistant supplied nonblank response text.
pub fn notification_for_claude_stop(event: &Value) -> Option<Notification> {
    if event.get("hook_event_name")?.as_str()? != "Stop"
        || event
            .get("last_assistant_message")?
            .as_str()?
            .trim()
            .is_empty()
    {
        return None;
    }
    Some(Notification {
        title: "Claude Code".into(),
        body: "Claude responded.".into(),
    })
}

/// Deliver a Windows toast through WinRT without launching a helper process.
/// Other platforms remain unsupported and return `false` for fail-open behavior.
pub fn send_notification(notification: Option<&Notification>) -> bool {
    let Some(notification) = notification else {
        return false;
    };
    deliver(notification)
}

#[cfg(windows)]
fn deliver(notification: &Notification) -> bool {
    send_windows_toast(notification).is_ok()
}

#[cfg(not(windows))]
fn deliver(notification: &Notification) -> bool {
    let _ = notification;
    false
}

#[cfg(windows)]
fn send_windows_toast(notification: &Notification) -> windows::core::Result<()> {
    use windows::{
        Data::Xml::Dom::XmlDocument,
        UI::Notifications::{ToastNotification, ToastNotificationManager},
        Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
        core::HSTRING,
    };

    // SAFETY: WinRT initialization and all projected API calls run on this hook thread.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
    let _apartment = WinRtApartment;

    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape_xml(&notification.title),
        escape_xml(&notification.body),
    )))?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    // Keep the same application ID used by the former Windows toast helper.
    let notifier =
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from("Oxcatalyst"))?;
    notifier.Show(&toast)
}

#[cfg(windows)]
struct WinRtApartment;

#[cfg(windows)]
impl Drop for WinRtApartment {
    fn drop(&mut self) {
        // SAFETY: paired with the successful RoInitialize call in send_windows_toast.
        unsafe { windows::Win32::System::WinRT::RoUninitialize() };
    }
}

#[cfg(windows)]
fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
