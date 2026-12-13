//! Codex notify-program adapter; failures never interrupt Codex.

#[path = "../codex_notification.rs"]
mod codex_notification;
#[path = "../desktop_notification.rs"]
mod desktop_notification;

fn main() {
    if let Some(argument) = std::env::args().last() {
        codex_notification::notify_codex_argument(&argument);
    }
}
