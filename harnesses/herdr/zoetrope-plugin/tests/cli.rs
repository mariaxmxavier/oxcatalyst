//! Seam 3: drives the plugin binary the way Herdr does, through its command
//! entries, with `HERDR_PLUGIN_CONTEXT_JSON`, `HERDR_BIN_PATH` and `ZOE_BIN`
//! pointed at stubs written into a temporary directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

struct Fixture {
    dir: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = std::env::temp_dir().join(format!("zoetrope-plugin-{name}-{nanos}"));
        fs::create_dir_all(dir.join("home")).unwrap();
        Fixture { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn log(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap_or_default()
    }

    /// Writes a `herdr.cmd` stub that logs its arguments, prints `pane.json`,
    /// or prints `fail.txt` and exits 1 when that file exists.
    fn herdr_stub(&self, pane_json: &str) -> PathBuf {
        let d = self.dir.display();
        fs::write(self.path("pane.json"), pane_json).unwrap();
        let script = format!(
            "@echo off\r\n\
             echo %* >> \"{d}\\herdr-calls.log\"\r\n\
             if exist \"{d}\\fail.txt\" (\r\n\
             type \"{d}\\fail.txt\"\r\n\
             exit /b 1\r\n\
             )\r\n\
             type \"{d}\\pane.json\"\r\n"
        );
        let p = self.path("herdr.cmd");
        fs::write(&p, script).unwrap();
        p
    }

    fn herdr_fails_with(&self, body: &str) {
        fs::write(self.path("fail.txt"), body).unwrap();
    }

    /// Writes a `zoe.cmd` stub that logs its arguments and the environment
    /// it was started with.
    fn zoe_stub(&self) -> PathBuf {
        let d = self.dir.display();
        let script = format!(
            "@echo off\r\n\
             echo %* > \"{d}\\zoe.log\"\r\n\
             echo CODEX_HOME=%CODEX_HOME%>> \"{d}\\zoe.log\"\r\n\
             echo HOME=%HOME%>> \"{d}\\zoe.log\"\r\n\
             exit /b 0\r\n"
        );
        let p = self.path("zoe.cmd");
        fs::write(&p, script).unwrap();
        p
    }

    fn run(&self, args: &[&str], context: &str, herdr: &Path, zoe: &Path) -> Output {
        self.run_env(args, context, herdr, zoe, &[])
    }

    /// Runs the plugin with `extra` set on top of a clean `CODEX_HOME`/`HOME`.
    fn run_env(
        &self,
        args: &[&str],
        context: &str,
        herdr: &Path,
        zoe: &Path,
        extra: &[(&str, &str)],
    ) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_zoetrope-plugin"));
        command
            .args(args)
            .env("HERDR_PLUGIN_CONTEXT_JSON", context)
            .env("HERDR_PLUGIN_ID", "oxcatalyst.zoetrope")
            .env("HERDR_BIN_PATH", herdr)
            .env("ZOE_BIN", zoe)
            .env("USERPROFILE", self.dir.join("home"))
            .env_remove("CODEX_HOME")
            .env_remove("HOME")
            .stdin(Stdio::null());
        for (key, value) in extra {
            command.env(key, value);
        }
        command.output().unwrap()
    }
}

fn pane_json(label: &str, agent: &str, agent_session: &str) -> String {
    format!(
        r#"{{"result":{{"pane":{{"pane_id":"p_1","label":"{label}","agent":"{agent}","agent_session":{agent_session}}},"type":"pane_info"}}}}"#
    )
}

fn session(agent: &str, kind: &str, value: &str) -> String {
    format!(r#"{{"source":"hook","agent":"{agent}","kind":"{kind}","value":"{value}"}}"#)
}

const FOCUSED: &str = r#"{"focused_pane_id":"p_1"}"#;

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn pane_runs_zoe_for_a_claude_session() {
    let f = Fixture::new("claude");
    let herdr = f.herdr_stub(&pane_json(
        "",
        "claude",
        &session("claude", "id", "sess-123"),
    ));
    let zoe = f.zoe_stub();
    let out = f.run(&["pane"], FOCUSED, &herdr, &zoe);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let zoe_log = f.log("zoe.log");
    assert!(
        zoe_log.starts_with("--provider claude --follow sess-123"),
        "zoe log: {zoe_log}"
    );
    assert!(f.log("herdr-calls.log").contains("pane get p_1"));
}

#[test]
fn pane_runs_zoe_for_a_codex_session_with_the_users_codex_home() {
    let f = Fixture::new("codex");
    let herdr = f.herdr_stub(&pane_json("", "codex", &session("codex", "id", "thread-9")));
    let zoe = f.zoe_stub();
    let codex_home = f.dir.join("custom-codex");
    let codex_home = codex_home.display().to_string();
    let out = f.run_env(
        &["pane"],
        FOCUSED,
        &herdr,
        &zoe,
        &[("CODEX_HOME", codex_home.as_str())],
    );
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let zoe_log = f.log("zoe.log");
    assert!(
        zoe_log.starts_with("--provider codex --follow thread-9"),
        "zoe log: {zoe_log}"
    );
    assert!(
        zoe_log.contains(&format!("CODEX_HOME={codex_home}")),
        "zoe log: {zoe_log}"
    );
}

#[test]
fn pane_does_not_inject_codex_home_or_home_for_codex() {
    let f = Fixture::new("codex-no-inject");
    let herdr = f.herdr_stub(&pane_json("", "codex", &session("codex", "id", "thread-9")));
    let zoe = f.zoe_stub();
    let codex_home = f.dir.join("custom-codex").display().to_string();
    let out = f.run_env(
        &["pane"],
        FOCUSED,
        &herdr,
        &zoe,
        &[("CODEX_HOME", codex_home.as_str())],
    );
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let profile = f.dir.join("home").display().to_string();
    let zoe_log = f.log("zoe.log");
    assert!(!zoe_log.contains(&profile), "zoe log: {zoe_log}");
}

#[test]
fn pane_for_codex_without_codex_home_points_to_oxide_doctor() {
    let f = Fixture::new("codex-unset");
    let herdr = f.herdr_stub(&pane_json("", "codex", &session("codex", "id", "thread-9")));
    let zoe = f.zoe_stub();
    let out = f.run(&["pane"], FOCUSED, &herdr, &zoe);
    assert!(!out.status.success());
    let message = stderr(&out);
    assert!(message.contains("CODEX_HOME is not set"), "{message}");
    assert!(
        message.contains("oxide-shell doctor codex --fix"),
        "{message}"
    );
    assert!(f.log("zoe.log").is_empty());
}

#[test]
fn pane_for_claude_runs_without_codex_home() {
    let f = Fixture::new("claude-no-codex-home");
    let herdr = f.herdr_stub(&pane_json("", "claude", &session("claude", "id", "sess-7")));
    let zoe = f.zoe_stub();
    let out = f.run(&["pane"], FOCUSED, &herdr, &zoe);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(
        f.log("zoe.log")
            .starts_with("--provider claude --follow sess-7")
    );
}

#[test]
fn pane_without_a_focused_pane_fails_with_a_message() {
    let f = Fixture::new("no-focus");
    let herdr = f.herdr_stub(&pane_json("", "claude", &session("claude", "id", "s")));
    let zoe = f.zoe_stub();
    let out = f.run(&["pane"], "{}", &herdr, &zoe);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("no focused pane"), "{}", stderr(&out));
    assert!(f.log("zoe.log").is_empty());
}

#[test]
fn pane_running_another_agent_fails_with_a_message() {
    let f = Fixture::new("wrong-agent");
    let herdr = f.herdr_stub(&pane_json("", "gemini", &session("gemini", "id", "s")));
    let zoe = f.zoe_stub();
    let out = f.run(&["pane"], FOCUSED, &herdr, &zoe);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("not claude or codex"),
        "{}",
        stderr(&out)
    );
    assert!(f.log("zoe.log").is_empty());
}

#[test]
fn pane_without_an_agent_session_fails_with_a_message() {
    let f = Fixture::new("no-session");
    let herdr = f.herdr_stub(&pane_json("", "", "null"));
    let zoe = f.zoe_stub();
    let out = f.run(&["pane"], FOCUSED, &herdr, &zoe);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("no agent session"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn pane_with_a_non_id_session_kind_fails_with_a_message() {
    let f = Fixture::new("wrong-kind");
    let herdr = f.herdr_stub(&pane_json("", "claude", &session("claude", "name", "x")));
    let zoe = f.zoe_stub();
    let out = f.run(&["pane"], FOCUSED, &herdr, &zoe);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("kind is name"), "{}", stderr(&out));
}

#[test]
fn herdr_error_is_shown_in_the_pane() {
    let f = Fixture::new("herdr-error");
    let herdr = f.herdr_stub("");
    f.herdr_fails_with(r#"{"error":{"message":"pane not found"}}"#);
    let zoe = f.zoe_stub();
    let out = f.run(&["pane"], FOCUSED, &herdr, &zoe);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("pane not found"), "{}", stderr(&out));
    assert!(f.log("zoe.log").is_empty());
}

#[test]
fn missing_herdr_binary_is_reported() {
    let f = Fixture::new("no-herdr");
    let zoe = f.zoe_stub();
    let out = f.run(&["pane"], FOCUSED, &f.dir.join("missing-herdr.exe"), &zoe);
    assert!(!out.status.success());
    assert!(
        stderr(&out).contains("cannot run Herdr"),
        "{}",
        stderr(&out)
    );
}

#[test]
fn missing_zoe_is_reported() {
    let f = Fixture::new("no-zoe");
    let herdr = f.herdr_stub(&pane_json("", "claude", &session("claude", "id", "s")));
    let out = f.run(&["pane"], FOCUSED, &herdr, &f.dir.join("missing-zoe.exe"));
    assert!(!out.status.success());
    assert!(stderr(&out).contains("zoe not found"), "{}", stderr(&out));
}

#[test]
fn open_places_the_graph_pane_with_the_default_overlay() {
    let f = Fixture::new("open");
    let herdr = f.herdr_stub(&pane_json("", "claude", &session("claude", "id", "s")));
    let zoe = f.zoe_stub();
    let out = f.run(&["open"], FOCUSED, &herdr, &zoe);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(
        f.log("herdr-calls.log").contains(
            "plugin pane open --plugin oxcatalyst.zoetrope --entrypoint graph --placement overlay"
        ),
        "calls: {}",
        f.log("herdr-calls.log")
    );
}

#[test]
fn open_split_and_open_tab_pass_their_placement() {
    let f = Fixture::new("placement");
    let herdr = f.herdr_stub(&pane_json("", "claude", &session("claude", "id", "s")));
    let zoe = f.zoe_stub();
    assert!(
        f.run(&["open", "split"], FOCUSED, &herdr, &zoe)
            .status
            .success()
    );
    assert!(f.log("herdr-calls.log").contains("--placement split"));
    assert!(
        f.run(&["open", "tab"], FOCUSED, &herdr, &zoe)
            .status
            .success()
    );
    assert!(f.log("herdr-calls.log").contains("--placement tab"));
}

#[test]
fn open_with_an_unknown_placement_is_a_usage_error() {
    let f = Fixture::new("bad-placement");
    let herdr = f.herdr_stub(&pane_json("", "claude", &session("claude", "id", "s")));
    let zoe = f.zoe_stub();
    let out = f.run(&["open", "sideways"], FOCUSED, &herdr, &zoe);
    assert_eq!(out.status.code(), Some(2));
    assert!(f.log("herdr-calls.log").is_empty());
}

#[test]
fn open_on_the_plugins_own_pane_closes_it() {
    let f = Fixture::new("close");
    let herdr = f.herdr_stub(&pane_json("zoetrope", "", "null"));
    let zoe = f.zoe_stub();
    let out = f.run(&["open"], FOCUSED, &herdr, &zoe);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let calls = f.log("herdr-calls.log");
    assert!(calls.contains("plugin pane close p_1"), "calls: {calls}");
    assert!(!calls.contains("plugin pane open"), "calls: {calls}");
}

#[test]
fn open_reports_herdr_errors_on_stderr() {
    let f = Fixture::new("open-error");
    let herdr = f.herdr_stub("");
    f.herdr_fails_with(r#"{"error":{"message":"no workspace"}}"#);
    let zoe = f.zoe_stub();
    let out = f.run(&["open"], FOCUSED, &herdr, &zoe);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("no workspace"), "{}", stderr(&out));
}
