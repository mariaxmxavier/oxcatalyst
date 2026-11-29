import { test, expect } from 'bun:test';
import { mkdtempSync, writeFileSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { check } from '../../ai/shared/hooks/checks/python-format.mjs';
import { editedPythonFiles } from '../../ai/shared/hooks/python-files.mjs';
import { spawnSync } from 'node:child_process';
import { ROOT } from '../../scripts/harness/lib.ts';

test('Codex patch move checks the destination file', () => {
  const cwd = mkdtempSync(join(tmpdir(), 'python-move-'));
  try {
    const file = join(cwd, 'new.py');
    writeFileSync(file, 'x = 1\n');
    const command = '*** Begin Patch\n*** Update File: old.py\n*** Move to: new.py\n@@\n-x=1\n+x = 1\n*** End Patch';
    const files = editedPythonFiles({ cwd, hook_event_name: 'PostToolUse', tool_name: 'apply_patch', tool_input: { command } });
    expect(files).toEqual([file]);
  } finally { rmSync(cwd, { recursive: true, force: true }); }
});

test('reports reformatted Python and allows when Black is missing', () => {
  const cwd = mkdtempSync(join(tmpdir(), 'python-format-'));
  try {
    const file = join(cwd, 'a.py');
    writeFileSync(file, 'x=1\n');
    const event = { cwd, hook_event_name: 'PostToolUse', tool_name: 'Write', tool_input: { file_path: 'a.py' } };
    expect(check(event, { run: () => ({ error: new Error('missing') }) })).toBeNull();
    expect(check(event, { run: () => ({ status: 1, stderr: 'invalid configuration' }) })).toBeNull();
    expect(check(event, { run: () => ({ status: 123, stderr: 'error: cannot format a.py: Cannot parse: 1:2' }) }).context).toContain('Cannot parse');
    const result = check(event, { run: (_cmd, args) => { writeFileSync(args[1], 'x = 1\n'); return { status: 0, stderr: '' }; } });
    expect(result.context).toContain('Black formatted');
    expect(readFileSync(file, 'utf8')).toBe('x = 1\n');
  } finally { rmSync(cwd, { recursive: true, force: true }); }
});

test('docstring inspection keeps nested function control flow and Args sections scoped', () => {
  const cwd = mkdtempSync(join(tmpdir(), 'python-docstrings-'));
  try {
    const file = join(cwd, 'a.py');
    writeFileSync(file, `"""Example module."""\n\ndef outer(value):\n    """Perform work.\n\n    Args:\n        value: A value.\n    """\n    def inner():\n        """Return a value.\n\n        Returns:\n            A value.\n        """\n        return 1\n    inner()\n\ndef misplaced(value):\n    """Perform work.\n\n    Args:\n        other: Other value.\n\n    Returns:\n        value: Not an argument entry.\n    """\n`);
    const python = Bun.which('python3') ?? Bun.which('python');
    expect(python).toBeTruthy();
    const result = spawnSync(python!, [join(ROOT, 'ai/shared/hooks/python-docstrings.py'), file], { encoding: 'utf8' });
    expect(result.status).toBe(0);
    expect(result.stdout).not.toContain('outer: missing Returns');
    expect(result.stdout).toContain('misplaced: missing Args entry for value');
  } finally { rmSync(cwd, { recursive: true, force: true }); }
});
