"""Keep an agent harness user directory (such as ~/.claude or ~/.codex) equal to its oxcatalyst image.

The oxcatalyst checkout declares each harness in harnesses.toml:

    [[harnesses]]
    id = "claude"
    manifest = "harnesses/claude/harness.toml"
    platforms = ["windows", "linux", "macos"]
    clean_on_install = true

The manifest lists the entries that belong in the harness directory (link or copy) and the
harness's own runtime state, which is never touched. Everything else is an extra:

    install  apply every harness, then clean those declared with clean_on_install
    status   report entries, extras and untracked files inside linked sources; exit 1 if not in sync
    apply    create or repair every entry; anything in the way is moved to the backup folder
    clean    apply, then move every extra to the backup folder

Every action takes an optional harness id (claude or codex); without one it covers all harnesses.

Backups go to <harness dir>-backups/<UTC timestamp>/, next to the harness directory.
"""

import argparse
from dataclasses import dataclass
from datetime import datetime, timezone
import filecmp
import fnmatch
import json
import os
from pathlib import Path
from string import Template
import shutil
import stat
import subprocess
import sys
import tomllib
from uuid import uuid4


DEFAULT_ROOT = Path(__file__).resolve().parents[2]
PLATFORM = {"win32": "windows", "darwin": "macos"}.get(sys.platform, "linux")
MODES = ("link", "copy")
MANIFEST_MODES = (*MODES, "children")


@dataclass(frozen=True)
class Entry:
    name: str
    source: Path
    mode: str
    destination: Path
    boundary: Path
    archive_name: Path


@dataclass(frozen=True)
class Harness:
    id: str
    root: Path
    target: Path
    entries: tuple
    keep: frozenset
    containers: tuple
    clean_on_install: bool

    @property
    def backup_root(self):
        return self.target.with_name(f"{self.target.name}-backups")


def harness_target(harness_id, home=None):
    home = Path(home) if home else Path.home()
    if harness_id == "claude":
        override = os.environ.get("CLAUDE_CONFIG_DIR")
        return Path(override) if override else home / ".claude"
    if harness_id == "codex":
        override = os.environ.get("CODEX_HOME")
        if override:
            target = Path(override).expanduser()
            if not target.is_absolute():
                raise ValueError("CODEX_HOME must be an absolute path")
            return target
        return home / ".codex"
    raise ValueError(f"{harness_id}: no target directory is known for this harness")


def relative_parts(name, allow_glob=False):
    if not isinstance(name, str) or not name or "\\" in name or name.startswith("/") or ":" in name:
        return None
    parts = name.split("/")
    if any(part in ("", ".", "..") for part in parts):
        return None
    if not allow_glob and any(any(char in part for char in "*?[]") for part in parts):
        return None
    return tuple(parts)


def _keep_matches(path, keep):
    path = Path(path).as_posix()
    for pattern in keep:
        if path == pattern:
            return True
        if "/" not in pattern and "/" not in path and any(char in pattern for char in "*?[]"):
            if fnmatch.fnmatchcase(path, pattern):
                return True
    return False


def _has_kept_descendant(path, keep):
    path = Path(path).as_posix()
    prefix = f"{path}/"
    return any(pattern.startswith(prefix) for pattern in keep)


def _safe_target(raw, home):
    target = Path(Template(raw).substitute(HOME=str(home))).expanduser()
    if not target.is_absolute():
        raise ValueError(f"target must be an absolute path: {target}")
    return target.parent.resolve() / target.name


def load_harness(root, harness_id, home=None):
    root = Path(root).resolve()
    with (root / "harnesses.toml").open("rb") as handle:
        declared = {h["id"]: h for h in tomllib.load(handle).get("harnesses", [])}
    if harness_id not in declared:
        raise ValueError(f"{harness_id}: not declared in {root / 'harnesses.toml'}")
    declaration = declared[harness_id]
    manifest_path = (root / declaration["manifest"]).resolve()
    with manifest_path.open("rb") as handle:
        manifest = tomllib.load(handle)
    if manifest.get("version") != 1:
        raise ValueError(f"{manifest_path}: unsupported manifest version")
    clean_on_install = declaration.get("clean_on_install", True)
    if not isinstance(clean_on_install, bool):
        raise ValueError(f"{root / 'harnesses.toml'}: {harness_id}.clean_on_install must be a boolean")

    entries = []
    containers = []
    home = Path(home) if home else Path.home()
    codex_target = harness_target(harness_id, home)
    codex_target = codex_target.parent.resolve() / codex_target.name
    for item in manifest.get("entries", []):
        name, mode = item["name"], item["mode"]
        source = (root / item["source"]).resolve()
        parts = relative_parts(name)
        if parts is None or mode not in MANIFEST_MODES or not source.is_relative_to(root):
            raise ValueError(f"{manifest_path}: invalid entry {item}")
        if not source.exists():
            raise ValueError(f"{name}: missing source {source}")
        if mode == "copy" and not source.is_file():
            raise ValueError(f"{name}: copy entries must be files")
        if mode == "children" and "target" not in item:
            # One link per skill folder inside the harness home (e.g. ~/.claude/skills/<skill>), so
            # the home folder stays a real directory and anything the harness adds there is an extra.
            if not source.is_dir():
                raise ValueError(f"{name}: children entries require a directory source")
            for child in sorted(source.iterdir(), key=lambda path: path.name):
                if child.name.startswith(".") or child.is_symlink() or not child.is_dir() or not (child / "SKILL.md").is_file():
                    continue
                entries.append(Entry(
                    f"{name}/{child.name}", child.resolve(), "link", codex_target.joinpath(*parts, child.name),
                    codex_target, Path(*parts, child.name),
                ))
            continue
        if mode == "children":
            if not source.is_dir():
                raise ValueError(f"{name}: children entries require a directory source and target")
            external_root = _safe_target(item["target"], home)
            if external_root == codex_target or external_root.is_relative_to(codex_target) or codex_target.is_relative_to(external_root):
                raise ValueError(f"{name}: children target overlaps the {harness_id} home")
            if external_root.is_symlink():
                raise ValueError(f"{external_root}: children target must be a real directory")
            if os.path.lexists(external_root) and not external_root.is_dir():
                raise ValueError(f"{external_root}: children target must be a directory")
            if external_root.is_relative_to(root) or root.is_relative_to(external_root):
                raise ValueError(f"{external_root}: children target must be outside {root}")
            containers.append(external_root)
            for child in sorted(source.iterdir(), key=lambda path: path.name):
                if child.name.startswith(".") or child.is_symlink() or not child.is_dir() or not (child / "SKILL.md").is_file():
                    continue
                child_destination = external_root / child.name
                entries.append(Entry(
                    f"{name}/{child.name}", child.resolve(), "link", child_destination,
                    external_root, Path("external") / name / child.name,
                ))
            continue
        destination = codex_target.joinpath(*parts)
        entries.append(Entry(name, source, mode, destination, codex_target, Path(*parts)))
    names = [e.name for e in entries]
    keep = frozenset(manifest.get("runtime", {}).get("keep", []))
    if (
        len(set(names)) != len(names)
        or not all(relative_parts(pattern, allow_glob=True) for pattern in keep)
        or any("/" in pattern and any(char in pattern for char in "*?[]") for pattern in keep)
        or any(_keep_matches(e.name, keep) for e in entries if e.boundary == codex_target)
    ):
        raise ValueError(f"{manifest_path}: duplicate entry names or entries listed as runtime state")

    target = codex_target
    if target.is_symlink() or target.is_relative_to(root) or root.is_relative_to(target):
        raise ValueError(f"{target}: harness directory must be a real directory outside {root}")
    destinations = [entry.destination for entry in entries]
    for index, destination in enumerate(destinations):
        if any(destination == other or destination.is_relative_to(other) or other.is_relative_to(destination)
               for other in destinations[index + 1:]):
            raise ValueError(f"{manifest_path}: overlapping entry targets at {destination}")
    return Harness(harness_id, root, target, tuple(entries), keep, tuple(containers), clean_on_install)


def blocked_parent(path, boundary):
    current = path.parent
    while current != boundary:
        if os.path.lexists(current) and (is_reparse_point(current) or not current.is_dir()):
            return current
        current = current.parent
        if not current.is_relative_to(boundary):
            return boundary
    return None


def is_reparse_point(path):
    if path.is_symlink():
        return True
    try:
        attributes = path.lstat().st_file_attributes
    except (AttributeError, OSError):
        return False
    return bool(attributes & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0x400))


def entry_status(entry, harness=None):
    path = entry.destination
    if blocked_parent(path, entry.boundary):
        return "conflict"
    if entry.mode == "link":
        if path.is_symlink() and path.resolve() == entry.source:
            return "ok"
    elif path.is_file() and not path.is_symlink():
        if harness and harness.id == "codex" and entry.name == "config.toml":
            try:
                expected = entry.source.read_text(encoding="utf-8")
                expected += codex_hook_state_text(codex_hook_state(harness, entry))
                return (
                    "ok"
                    if path.read_text(encoding="utf-8") == expected
                    else "drifted"
                )
            except (OSError, UnicodeDecodeError):
                return "drifted"
        return "ok" if filecmp.cmp(path, entry.source, shallow=False) else "drifted"
    return "conflict" if os.path.lexists(path) else "missing"


def extras(harness):
    if not harness.target.is_dir():
        return []
    managed = {e.name for e in harness.entries if e.boundary == harness.target}
    found = []

    def visit(path):
        relative = path.relative_to(harness.target).as_posix()
        if relative in managed or _keep_matches(relative, harness.keep):
            return
        has_managed_descendant = any(name.startswith(f"{relative}/") for name in managed)
        has_keep_descendant = _has_kept_descendant(relative, harness.keep)
        if has_managed_descendant or has_keep_descendant:
            if not is_reparse_point(path) and path.is_dir():
                for child in sorted(path.iterdir(), key=lambda item: item.name):
                    visit(child)
            else:
                found.append(relative)
            return
        found.append(relative)

    for child in sorted(harness.target.iterdir(), key=lambda item: item.name):
        visit(child)
    return found


def container_extras(harness):
    """Items in an external children folder (such as ~/.agents/skills) that no entry declares."""
    managed = {e.destination for e in harness.entries}
    found = []
    for container in harness.containers:
        if not container.is_dir() or container.is_symlink():
            continue
        name = next(e.archive_name.parent for e in harness.entries if e.boundary == container) \
            if any(e.boundary == container for e in harness.entries) else Path("external") / container.name
        for child in sorted(container.iterdir(), key=lambda item: item.name):
            if child not in managed:
                found.append((child, name / child.name))
    return found


def foreign_files(harness):
    linked = [e for e in harness.entries if e.mode == "link" and e.source.is_dir()]
    if not linked or shutil.which("git") is None:
        return []
    found = []
    for entry in linked:
        result = subprocess.run(
            ["git", "-C", str(harness.root), "ls-files", "--others", "--exclude-standard", "--",
             entry.source.relative_to(harness.root).as_posix()],
            capture_output=True, text=True, check=False,
        )
        if result.returncode == 0:
            found += [line for line in result.stdout.splitlines() if line]
    return found


def report(harness):
    rows = [
        (entry_status(e, harness), e.name, f"{e.mode} {e.source}")
        for e in harness.entries
    ]
    rows += [("extra", name, "not part of the harness") for name in extras(harness)]
    rows += [("extra", str(path), "not part of the harness") for path, _ in container_extras(harness)]
    rows += [("foreign", path, "untracked file inside a linked source") for path in foreign_files(harness)]
    return rows


def print_event(kind, name, detail):
    """Default event sink: the tab-separated lines the harness actions print."""
    if kind == "ok":
        return
    print(f"{'backup' if kind == 'extra' else kind}\t{name}\t{detail}", flush=True)


class Backup:
    def __init__(self, harness, dry_run, log=print_event):
        self.log = log
        stamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
        self.folder = harness.backup_root / f"{stamp}-{uuid4().hex[:6]}"
        self.dry_run = dry_run

    def move(self, path, archive_name=None, kind="backup"):
        archive_name = Path(archive_name) if archive_name is not None else Path(path.name)
        destination = self.folder / archive_name
        self.log(kind, str(path), str(destination))
        if not self.dry_run:
            destination.parent.mkdir(parents=True, exist_ok=True)
            os.replace(path, destination)


def install_entry(entry, path, preserved_hook_state=None):
    path.parent.mkdir(parents=True, exist_ok=True)
    if entry.mode == "link":
        path.symlink_to(entry.source, target_is_directory=entry.source.is_dir())
        return
    staging = path.with_name(f".{path.name}.{uuid4().hex[:8]}.tmp")
    shutil.copyfile(entry.source, staging)
    append_codex_hook_state(staging, preserved_hook_state or {})
    os.replace(staging, path)


def codex_hook_state(harness, entry):
    """Return Codex-owned hook state to preserve while replacing its managed config copy.

    Codex stores hook trust hashes in ``config.toml``. Carrying those exact values forward keeps
    previously reviewed hooks trusted; Codex still rejects them if the hook definition changed.
    """
    if (
        harness.id != "codex"
        or entry.name != "config.toml"
        or not entry.destination.is_file()
        or entry.destination.is_symlink()
    ):
        return {}
    try:
        current = tomllib.loads(entry.destination.read_text(encoding="utf-8"))
        source_text = entry.source.read_text(encoding="utf-8")
        source = tomllib.loads(source_text)
    except (OSError, UnicodeDecodeError, tomllib.TOMLDecodeError):
        return {}
    current_hooks = current.get("hooks", {})
    source_hooks = source.get("hooks", {})
    if "hooks" in source and not isinstance(source_hooks, dict):
        return {}
    current_state = (
        current_hooks.get("state", {}) if isinstance(current_hooks, dict) else {}
    )
    source_state = (
        source_hooks.get("state", {}) if isinstance(source_hooks, dict) else {}
    )
    if not isinstance(current_state, dict) or not isinstance(source_state, dict):
        return {}

    preserved = {}
    for key, state in current_state.items():
        if (
            key in source_state
            or not isinstance(key, str)
            or not isinstance(state, dict)
        ):
            continue
        fields = {}
        for name in ("trusted_hash", "trusted_content_hash"):
            if isinstance(state.get(name), str):
                fields[name] = state[name]
        if isinstance(state.get("enabled"), bool):
            fields["enabled"] = state["enabled"]
        if fields:
            preserved[key] = fields
    try:
        tomllib.loads(source_text + codex_hook_state_text(preserved))
    except tomllib.TOMLDecodeError:
        return {}
    return preserved


def codex_hook_state_text(state):
    """Render existing Codex hook state as TOML tables."""
    if not state:
        return ""
    lines = [""]
    for key, fields in state.items():
        lines.append(f"[hooks.state.{json.dumps(key, ensure_ascii=False)}]")
        for name, value in fields.items():
            rendered = (
                json.dumps(value, ensure_ascii=False)
                if isinstance(value, str)
                else str(value).lower()
            )
            lines.append(f"{name} = {rendered}")
        lines.append("")
    return "\n".join(lines)


def append_codex_hook_state(path, state):
    """Append existing Codex hook state without creating trust for new hook definitions."""
    if state:
        with path.open("a", encoding="utf-8", newline="") as config:
            config.write(codex_hook_state_text(state))


def apply(harness, dry_run=False, clean=False, log=print_event):
    """Create or repair every entry, reporting each one to log(kind, name, detail).

    kind is "ok" (unchanged), "link" or "copy" (installed), "backup" (moved out of the way)
    or "extra" (unmanaged item moved to the backup folder by clean)."""
    backup = Backup(harness, dry_run, log)
    if not dry_run:
        harness.target.mkdir(parents=True, exist_ok=True)
        for container in harness.containers:
            if container.is_symlink():
                raise ValueError(f"{container}: children target must be a real directory")
            container.mkdir(parents=True, exist_ok=True)
    changed = 0
    for entry in harness.entries:
        path = entry.destination
        parent_conflict = blocked_parent(path, entry.boundary)
        if parent_conflict is not None:
            parent_archive = parent_conflict.relative_to(entry.boundary)
            backup.move(parent_conflict, parent_archive)
            changed += 1
        status = (
            "missing"
            if parent_conflict is not None and dry_run
            else entry_status(entry, harness)
        )
        if status == "ok":
            log("ok", entry.name, str(entry.source))
            continue
        preserved_hook_state = codex_hook_state(harness, entry)
        if status in ("conflict", "drifted"):
            backup.move(path, entry.archive_name)
        log(entry.mode, entry.name, str(entry.source))
        if not dry_run:
            install_entry(entry, path, preserved_hook_state)
        changed += 1
    if clean:
        for name in extras(harness):
            backup.move(harness.target.joinpath(*name.split("/")), Path(name), kind="extra")
            changed += 1
        for path, archive_name in container_extras(harness):
            backup.move(path, archive_name, kind="extra")
            changed += 1
    return changed


def declared_ids(root):
    with (Path(root).resolve() / "harnesses.toml").open("rb") as handle:
        return [h["id"] for h in tomllib.load(handle).get("harnesses", [])]


def main(argv=None):
    parser = argparse.ArgumentParser(prog="oxcatalyst", description=__doc__.splitlines()[0])
    parser.add_argument("--source", type=Path, default=os.environ.get("OXCATALYST_ROOT", DEFAULT_ROOT))
    actions = parser.add_subparsers(dest="action", required=True)
    for name, text in (
        ("install", "apply every harness, then clean those declared with clean_on_install"),
        ("status", "report differences; exit 1 when not in sync"),
        ("apply", "create or repair managed entries"),
        ("clean", "apply, then move every unmanaged item to the backup folder"),
    ):
        action = actions.add_parser(name, help=text)
        action.add_argument("harness", nargs="?", help="harness id from harnesses.toml, such as claude")
        if name != "status":
            action.add_argument("-n", "--dry-run", action="store_true", help="print the plan only")
    args = parser.parse_args(argv)
    status = 0
    try:
        ids = [args.harness] if args.harness else declared_ids(args.source)
        for harness_id in ids:
            harness = load_harness(args.source, harness_id)
            if args.action == "status":
                rows = report(harness)
                for row in rows:
                    print("\t".join(row))
                print(f"{harness.id}: {harness.target}")
                if not all(state == "ok" for state, _, _ in rows):
                    status = 1
                continue
            clean = args.action == "clean" or (args.action == "install" and harness.clean_on_install)
            changed = apply(harness, dry_run=args.dry_run, clean=clean)
            if clean:
                for path in foreign_files(harness):
                    print(f"warning\t{path}\tuntracked file inside a linked source; commit or delete it")
            if changed == 0:
                print(f"{harness.id}: in sync ({harness.target})")
            elif args.dry_run:
                print(f"{harness.id}: dry run, {changed} change(s) planned, nothing changed")
    except (OSError, ValueError, KeyError) as error:
        print(f"oxcatalyst {args.action}: {error}", file=sys.stderr)
        return 1
    return status


if __name__ == "__main__":
    sys.exit(main())
