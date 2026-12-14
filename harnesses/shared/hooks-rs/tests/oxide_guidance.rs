use oxcatalyst_hooks::{oxide_claude, oxide_codex, oxide_guidance};

#[test]
fn guidance_names_oxide_and_forbids_powershell_and_wsl_fallback() {
    for text in [oxide_guidance::SHELL_CONTEXT, oxide_guidance::CODEX_CONTEXT] {
        assert!(text.contains("Oxide"));
        assert!(text.contains("/c/dir"));
        assert!(text.contains("Never fall back to PowerShell"));
        assert!(text.contains("WSL"));
        assert!(!text.contains("bash.exe\"") && !text.contains(" bash.exe"));
        assert!(!text.contains("oxide-bash"));
    }
    assert!(oxide_guidance::CODEX_CONTEXT.contains("`oxide` MCP tool"));
}

#[test]
fn codex_context_is_the_oxide_guidance() {
    assert_eq!(oxide_codex::BASH_CONTEXT, oxide_guidance::CODEX_CONTEXT);
}

#[test]
fn claude_session_start_adds_guidance_when_the_shell_is_healthy() {
    let _ = oxide_claude::GUIDANCE;
    assert_eq!(oxide_claude::GUIDANCE, oxide_guidance::SHELL_CONTEXT);
}
