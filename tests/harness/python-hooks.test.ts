import { test, expect } from 'bun:test';
import { mkdtempSync, writeFileSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { check } from '../../ai/shared/hooks/checks/python-format.mjs';

test('reports reformatted Python and allows when Black is missing', () => {
  const cwd = mkdtempSync(join(tmpdir(), 'python-format-'));
  try {
    const file = join(cwd, 'a.py');
    writeFileSync(file, 'x=1\n');
    const event = { cwd, hook_event_name: 'PostToolUse', tool_name: 'Write', tool_input: { file_path: 'a.py' } };
    expect(check(event, { run: () => ({ error: new Error('missing') }) })).toBeNull();
    const result = check(event, { run: (_cmd, args) => { writeFileSync(args[1], 'x = 1\n'); return { status: 0, stderr: '' }; } });
    expect(result.context).toContain('Black formatted');
    expect(readFileSync(file, 'utf8')).toBe('x = 1\n');
  } finally { rmSync(cwd, { recursive: true, force: true }); }
});
