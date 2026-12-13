//! Codex notify-program adapter; failures never interrupt Codex.

use oxcatalyst_hooks::codex_notification;

fn main() {
    if let Some(argument) = std::env::args().next_back() {
        codex_notification::notify_codex_argument(&argument);
    }
}
