import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[2]
CLI = ROOT / "scripts/deploy/agent_harness.py"

MANIFEST = """version = 1

[[entries]]
name = "CLAUDE.md"
source = "harness/CLAUDE.md"
mode = "link"

[[entries]]
name = "settings.json"
source = "harness/settings.json"
mode = "copy"

[[entries]]
name = "skills"
source = "shared/skills"
mode = "link"

[runtime]
keep = ["projects", ".credentials.json"]
"""


class AgentHarnessTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        base = Path(temporary.name)
        self.home = base / "home"
        self.home.mkdir()
        self.root = base / "checkout"
        (self.root / "harness").mkdir(parents=True)
        (self.root / "shared/skills/demo").mkdir(parents=True)
        (self.root / "harness/CLAUDE.md").write_text("instructions\n", encoding="utf-8")
        (self.root / "harness/settings.json").write_text('{"tui": "fullscreen"}\n', encoding="utf-8")
        (self.root / "shared/skills/demo/SKILL.md").write_text("---\nname: demo\n---\n", encoding="utf-8")
        (self.root / "harness/harness.toml").write_text(MANIFEST, encoding="utf-8")
        (self.root / "harnesses.toml").write_text(
            '[[harnesses]]\nid = "claude"\n'
            'manifest = "harness/harness.toml"\nplatforms = ["windows","linux","macos"]\n',
            encoding="utf-8",
        )
        self.env = {
            k: v for k, v in os.environ.items()
            if k not in ("CLAUDE_CONFIG_DIR", "CODEX_HOME")
        }
        self.env.update(HOME=str(self.home), USERPROFILE=str(self.home))
        self.target = self.home / ".claude"

    def invoke(self, *args, root=None):
        return subprocess.run(
            [
                sys.executable,
                str(CLI),
                "--source",
                str(root or self.root),
                args[0],
                "codex" if "CODEX_HOME" in self.env else "claude",
                *args[1:],
            ],
            env=self.env,
            capture_output=True,
            text=True,
            check=False,
        )

    def backups(self):
        folder = self.home / ".claude-backups"
        return sorted(p.relative_to(folder).as_posix() for p in folder.glob("*/*")) if folder.exists() else []

    def assert_in_sync(self):
        result = self.invoke("status")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_apply_creates_entries_and_is_idempotent(self):
        self.assertEqual(self.invoke("status").returncode, 1)
        result = self.invoke("apply")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue((self.target / "CLAUDE.md").is_symlink())
        self.assertEqual((self.target / "skills").resolve(), (self.root / "shared/skills").resolve())
        settings = self.target / "settings.json"
        self.assertFalse(settings.is_symlink())
        self.assertEqual(settings.read_text(), '{"tui": "fullscreen"}\n')
        self.assert_in_sync()
        again = self.invoke("apply")
        self.assertIn("in sync", again.stdout)
        self.assertEqual(self.backups(), [])

    def test_apply_regenerates_drifted_copy_and_backs_it_up(self):
        self.invoke("apply")
        (self.target / "settings.json").write_text('{"model": "opus"}\n', encoding="utf-8")
        status = self.invoke("status")
        self.assertEqual(status.returncode, 1)
        self.assertIn("drifted\tsettings.json", status.stdout)
        self.assertEqual(self.invoke("apply").returncode, 0)
        self.assertEqual((self.target / "settings.json").read_text(), '{"tui": "fullscreen"}\n')
        backup, = self.backups()
        self.assertTrue(backup.endswith("/settings.json"))

    def test_clean_keeps_runtime_and_moves_everything_else(self):
        self.target.mkdir()
        (self.target / "projects").mkdir()
        (self.target / "projects/history.jsonl").write_text("session", encoding="utf-8")
        (self.target / ".credentials.json").write_text("{}", encoding="utf-8")
        (self.target / "skills/other").mkdir(parents=True)
        (self.target / "statusline-command.sh").write_text("echo", encoding="utf-8")
        (self.target / "agents").mkdir()

        preview = self.invoke("clean", "--dry-run")
        self.assertEqual(preview.returncode, 0, preview.stderr)
        backup_sources = [
            Path(line.split("\t", 2)[1]).resolve()
            for line in preview.stdout.splitlines()
            if line.startswith("backup\t")
        ]
        self.assertIn((self.target / "statusline-command.sh").resolve(), backup_sources)
        self.assertTrue((self.target / "statusline-command.sh").exists())
        self.assertEqual(self.backups(), [])

        result = self.invoke("clean")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(sorted(p.name for p in self.target.iterdir()),
                         [".credentials.json", "CLAUDE.md", "projects", "settings.json", "skills"])
        self.assertEqual((self.target / "projects/history.jsonl").read_text(), "session")
        self.assertTrue((self.target / "skills").is_symlink())
        moved = {path.split("/", 1)[1] for path in self.backups()}
        self.assertEqual(moved, {"agents", "skills", "statusline-command.sh"})
        self.assert_in_sync()

    def test_status_reports_extra_entries(self):
        self.invoke("apply")
        (self.target / "commands").mkdir()
        result = self.invoke("status")
        self.assertEqual(result.returncode, 1)
        self.assertIn("extra\tcommands", result.stdout)

    def test_config_dir_override(self):
        override = self.home / "alt-claude"
        self.env["CLAUDE_CONFIG_DIR"] = str(override)
        self.assertEqual(self.invoke("apply").returncode, 0)
        self.assertTrue((override / "CLAUDE.md").is_symlink())
        self.assertFalse(self.target.exists())

    def test_refuses_linked_harness_directory(self):
        elsewhere = self.home / "elsewhere"
        elsewhere.mkdir()
        self.target.symlink_to(elsewhere, target_is_directory=True)
        result = self.invoke("apply")
        self.assertEqual(result.returncode, 1)
        self.assertIn("must be a real directory", result.stderr)
        self.assertEqual(list(elsewhere.iterdir()), [])

    def test_rejects_entry_escaping_the_checkout(self):
        manifest = self.root / "harness/harness.toml"
        manifest.write_text(MANIFEST.replace('source = "shared/skills"', 'source = "../outside"'),
                            encoding="utf-8")
        result = self.invoke("apply")
        self.assertEqual(result.returncode, 1)
        self.assertFalse(self.target.exists())

    def test_real_manifest(self):
        result = self.invoke("apply", root=ROOT)
        self.assertEqual(result.returncode, 0, result.stderr)
        result = self.invoke("status", root=ROOT)
        entries = [line.split("\t") for line in result.stdout.splitlines() if "\t" in line]
        self.assertTrue(entries)
        self.assertTrue(all(state in ("ok", "foreign") for state, *_ in entries), result.stdout)
        registry = tomllib.loads((ROOT / "harnesses.toml").read_text(encoding="utf-8"))
        self.assertEqual([h["id"] for h in registry["harnesses"]], ["claude", "codex"])
        manifest = tomllib.loads((ROOT / "harnesses/claude/harness.toml").read_text(encoding="utf-8"))
        for entry in manifest["entries"]:
            with self.subTest(entry=entry["name"]):
                path = self.target / entry["name"]
                self.assertEqual(path.is_symlink(), entry["mode"] == "link")

    def test_install_cleans_harness(self):
        self.target.mkdir()
        (self.target / "projects").mkdir()
        (self.target / "statusline-command.sh").write_text("echo", encoding="utf-8")
        (self.target / "commands").mkdir()
        result = self.invoke("install")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assert_in_sync()
        self.assertTrue((self.target / "projects").is_dir())
        moved = {path.split("/", 1)[1] for path in self.backups()}
        self.assertEqual(moved, {"commands", "statusline-command.sh"})
        again = self.invoke("install")
        self.assertIn("in sync", again.stdout)
        self.assertEqual({path.split("/", 1)[1] for path in self.backups()}, moved)

    def test_install_can_opt_out_of_clean(self):
        links = self.root / "harnesses.toml"
        links.write_text(links.read_text(encoding="utf-8") + "clean_on_install = false\n", encoding="utf-8")
        self.target.mkdir()
        (self.target / "commands").mkdir()
        self.assertEqual(self.invoke("install").returncode, 0)
        self.assertTrue((self.target / "commands").is_dir())
        self.assertTrue((self.target / "CLAUDE.md").is_symlink())

    def use_children_skills(self, target=None):
        mode = 'mode = "children"\n' + (f'target = "{target}"\n' if target else "")
        (self.root / "harness/harness.toml").write_text(
            MANIFEST.replace('source = "shared/skills"\nmode = "link"\n', 'source = "shared/skills"\n' + mode),
            encoding="utf-8",
        )

    def use_codex_home(self):
        """Configure the fixture as a Codex harness with config.toml as its copied entry."""
        self.env["CODEX_HOME"] = str(self.home / ".codex")
        self.target = self.home / ".codex"
        links = self.root / "harnesses.toml"
        links.write_text(
            links.read_text(encoding="utf-8").replace('id = "claude"', 'id = "codex"'),
            encoding="utf-8",
        )
        manifest = self.root / "harness/harness.toml"
        manifest.write_text(
            manifest.read_text(encoding="utf-8").replace(
                'name = "settings.json"', 'name = "config.toml"'
            ),
            encoding="utf-8",
        )

    def test_codex_apply_preserves_existing_hook_trust_hashes(self):
        """Replacing managed config preserves prior hashes but does not add new trust."""
        self.use_codex_home()
        source = self.root / "harness/settings.json"
        source.write_text(
            'model = "managed"\n[features]\nhooks = true\n', encoding="utf-8"
        )
        first_key = "file:C:\\Users\\test\\.codex\\hooks.json:pre_tool_use:0:0"
        second_key = "file:C:\\Users\\test\\.codex\\hooks.json:user_prompt_submit:0:0"
        old_config = (
            'model = "custom"\n'
            f"[hooks.state.{json.dumps(first_key)}]\n"
            'trusted_hash = "sha256:reviewed-one"\n'
            "enabled = false\n"
            f"[hooks.state.{json.dumps(second_key)}]\n"
            'trusted_hash = "sha256:reviewed-two"\n'
        )
        self.target.mkdir()
        (self.target / "config.toml").write_text(old_config, encoding="utf-8")

        result = self.invoke("apply")

        self.assertEqual(result.returncode, 0, result.stderr)
        installed = tomllib.loads(
            (self.target / "config.toml").read_text(encoding="utf-8")
        )
        state = installed["hooks"]["state"]
        self.assertEqual(
            state[first_key]["trusted_hash"], "sha256:reviewed-one"
        )
        self.assertEqual(state[first_key]["enabled"], False)
        self.assertEqual(
            state[second_key]["trusted_hash"], "sha256:reviewed-two"
        )
        self.assertEqual(set(state), {first_key, second_key})
        self.assertEqual(self.invoke("status").returncode, 0)
        backups = sorted((self.home / ".codex-backups").glob("*/*"))
        self.assertEqual(len(backups), 1)
        self.assertEqual(self.invoke("apply").returncode, 0)
        self.assertEqual(
            sorted((self.home / ".codex-backups").glob("*/*")), backups
        )

    def test_codex_apply_does_not_create_hook_trust_for_new_config(self):
        """Applying config with no old hook state does not mark any hook trusted."""
        self.use_codex_home()
        source = self.root / "harness/settings.json"
        source.write_text(
            'model = "managed"\n[features]\nhooks = true\n', encoding="utf-8"
        )
        self.target.mkdir()
        (self.target / "config.toml").write_text('model = "custom"\n', encoding="utf-8")

        result = self.invoke("apply")

        self.assertEqual(result.returncode, 0, result.stderr)
        installed = tomllib.loads(
            (self.target / "config.toml").read_text(encoding="utf-8")
        )
        self.assertNotIn("hooks", installed)

    def test_codex_apply_skips_trust_merge_for_inline_hooks_table(self):
        """An inline hooks table cannot be extended with state sub-tables."""
        self.use_codex_home()
        source = self.root / "harness/settings.json"
        source.write_text('hooks = { enabled = true }\n', encoding="utf-8")
        old_config = (
            'model = "custom"\n'
            '[hooks.state."prior-hook"]\n'
            'trusted_hash = "sha256:reviewed"\n'
        )
        self.target.mkdir()
        (self.target / "config.toml").write_text(old_config, encoding="utf-8")

        result = self.invoke("apply")

        self.assertEqual(result.returncode, 0, result.stderr)
        installed = tomllib.loads(
            (self.target / "config.toml").read_text(encoding="utf-8")
        )
        self.assertEqual(installed["hooks"], {"enabled": True})
        self.assertNotIn("state", installed["hooks"])

    def backed_up(self):
        folder = self.home / ".claude-backups"
        return {p.relative_to(next(folder.iterdir())).as_posix()
                for p in folder.glob("*/**/*")} if folder.exists() else set()

    def test_children_in_home_link_each_skill_and_clean_harness_additions(self):
        self.use_children_skills()
        (self.target / "skills/synced/account").mkdir(parents=True)
        (self.target / "skills/synced/account/SKILL.md").write_text("cloud", encoding="utf-8")
        result = self.invoke("clean")
        self.assertEqual(result.returncode, 0, result.stderr)
        skills = self.target / "skills"
        self.assertFalse(skills.is_symlink())
        self.assertEqual((skills / "demo").resolve(), (self.root / "shared/skills/demo").resolve())
        self.assertFalse((skills / "synced").exists())
        self.assertIn("skills/synced/account/SKILL.md", self.backed_up())
        self.assertFalse((self.root / "shared/skills/synced").exists())
        self.assert_in_sync()

    def test_children_replace_a_whole_folder_link(self):
        self.target.mkdir()
        (self.target / "skills").symlink_to(self.root / "shared/skills", target_is_directory=True)
        self.use_children_skills()
        result = self.invoke("clean")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertFalse((self.target / "skills").is_symlink())
        self.assertTrue((self.target / "skills/demo").is_symlink())
        self.assertTrue((self.root / "shared/skills/demo/SKILL.md").is_file())
        self.assert_in_sync()

    def test_clean_moves_unmanaged_items_from_external_children_folder(self):
        external = self.home / ".agents/skills"
        self.use_children_skills("${HOME}/.agents/skills")
        (external / "stray").mkdir(parents=True)
        result = self.invoke("clean")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertTrue((external / "demo").is_symlink())
        self.assertFalse((external / "stray").exists())
        self.assertIn("external/skills/stray", self.backed_up())
        self.assert_in_sync()


if __name__ == "__main__":
    unittest.main()
