//! Agent guidance for the Oxide shell, shared by the Claude and Codex SessionStart hooks.

/// Model context: the shell is named "Oxide" and must never be confused with Git Bash or WSL.
pub const SHELL_CONTEXT: &str = "Shell: the Bash tool is Oxide (a POSIX shell with built-in coreutils), not Git Bash and not WSL. Windows drive paths work as C:/dir and as /c/dir, and /tmp works. Built in: ls cat cp mv rm mkdir head tail wc sort uniq cut tr tee touch echo test. grep, sed, awk, xargs and which may be absent: prefer rg, and run `type -t <cmd>` before relying on a command. Never fall back to PowerShell or to C:\\Windows\\System32\\bash.exe (WSL); if a command is missing, say so instead of switching shells.";

/// Codex reaches Oxide through the `oxide` MCP tool and the PATH shim.
pub const CODEX_CONTEXT: &str = "Shell: use the `oxide` MCP tool (Oxide, a POSIX shell with built-in coreutils), not PowerShell and not WSL. Windows drive paths work as C:/dir and as /c/dir, and /tmp works. Run `type -t <cmd>` before relying on grep, sed, awk, xargs or which, which may be absent; prefer rg. Never fall back to PowerShell or to C:\\Windows\\System32\\bash.exe (WSL).";

/// Appends `text` to the `context` of a hook result, keeping any existing context first.
#[must_use]
pub fn append_context(mut value: serde_json::Value, text: &str) -> serde_json::Value {
    let context = match value.get("context").and_then(serde_json::Value::as_str) {
        Some(existing) if !existing.trim().is_empty() => format!("{existing}\n{text}"),
        _ => text.to_owned(),
    };
    value["context"] = serde_json::json!(context);
    value
}
