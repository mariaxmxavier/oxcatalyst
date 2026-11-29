import { test, expect } from 'bun:test';
import { mkdirSync, mkdtempSync, writeFileSync, readFileSync, readdirSync, rmSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { lint, mermaidBlocks, renderProblem, loadRenderer } from '../../ai/shared/skills/mermaid-graph/scripts/mermaid.mjs';
import { parseArgs, readSource, render, outputPath } from '../../ai/shared/skills/mermaid-graph/scripts/render.mjs';
import { checkFiles } from '../../ai/shared/skills/mermaid-graph/scripts/check.mjs';
import { themeRows } from '../../ai/shared/skills/mermaid-graph/scripts/themes.mjs';
import { renderDirectory } from '../../ai/shared/skills/mermaid-graph/scripts/batch.mjs';

const SKILL = fileURLToPath(new URL('../../ai/shared/skills/mermaid-graph', import.meta.url));
const SCRIPTS = join(SKILL, 'scripts');
const EXAMPLES = join(SKILL, 'assets/examples');
const ROOT = fileURLToPath(new URL('../..', import.meta.url));
const NODE = Bun.which('node') ?? process.execPath;

function withTmp<T>(prefix: string, fn: (dir: string) => T | Promise<T>): Promise<T> {
  const dir = mkdtempSync(join(tmpdir(), prefix));
  return Promise.resolve().then(() => fn(dir)).finally(() => rmSync(dir, { recursive: true, force: true }));
}

const FLOW = 'flowchart LR\n    A[Start] --> B[End]\n';
const BAD_TYPE = 'flowchrt LR\n    A --> B\n';

test('lint accepts every bundled example', () => {
  for (const name of readdirSync(EXAMPLES).filter((n) => n.endsWith('.mmd'))) {
    expect(lint(readFileSync(join(EXAMPLES, name), 'utf8'))).toEqual([]);
  }
});

test('lint reports structural problems with line numbers', () => {
  const unknown = lint(BAD_TYPE);
  expect(unknown).toHaveLength(1);
  expect(unknown[0].line).toBe(1);
  expect(unknown[0].message).toContain('unknown diagram type');

  const bracket = lint('flowchart LR\n    A[Start --> B\n');
  expect(bracket.some((p) => p.line === 2 && p.message.includes('unbalanced brackets'))).toBe(true);

  const openSub = lint('flowchart LR\n    subgraph S\n    A --> B\n');
  expect(openSub).toEqual([{ line: 2, message: '`subgraph` without a closing `end`' }]);

  const strayEnd = lint('flowchart LR\n    A --> B\n    end\n');
  expect(strayEnd).toEqual([{ line: 3, message: '`end` without a matching `subgraph`' }]);

  const noColon = lint('sequenceDiagram\n    Alice->>Bob\n');
  expect(noColon).toEqual([{ line: 2, message: 'message without text: write `A->>B: text`' }]);

  const openLoop = lint('sequenceDiagram\n    loop Retry\n    Alice->>Bob: ping\n');
  expect(openLoop).toEqual([{ line: 2, message: 'block without a closing `end`' }]);

  const unlabeled = lint('erDiagram\n    USER ||--o{ ORDER\n');
  expect(unlabeled).toEqual([{ line: 2, message: 'relationship without a label: write `A ||--o{ B : label`' }]);
});

test('lint skips the mermaid-skip marker and front matter, and rejects empty input', () => {
  expect(lint(`${BAD_TYPE}%% mermaid-skip\n`)).toEqual([]);
  expect(lint(`---\ntitle: Demo\n---\n${FLOW}`)).toEqual([]);
  expect(lint('   \n\n')).toEqual([{ line: 1, message: 'empty diagram' }]);
});

test('mermaidBlocks returns a whole .mmd file and fenced blocks of Markdown', () => {
  expect(mermaidBlocks('a.mmd', FLOW)).toEqual([{ line: 1, source: FLOW }]);
  expect(mermaidBlocks('a.mmd', '  \n')).toEqual([]);
  const md = ['# Title', '', '```mermaid', 'flowchart LR', '    A --> B', '```', '', 'text', '', '~~~mermaid', 'sequenceDiagram', '    A->>B: hi', '~~~', ''].join('\n');
  const blocks = mermaidBlocks('doc.md', md);
  // line is the first diagram line, one below each opening fence (lines 3 and 10)
  expect(blocks.map((b) => b.line)).toEqual([4, 11]);
  expect(blocks[0].source).toBe('flowchart LR\n    A --> B\n');
  expect(blocks[1].source).toBe('sequenceDiagram\n    A->>B: hi\n');
  expect(mermaidBlocks('notes.txt', md)).toEqual([]);
});

test('renderProblem explains unsupported types and passes renderable ones', async () => {
  const renderer = await loadRenderer();
  expect(renderer).toBeDefined();
  const gantt = await renderProblem('gantt\n    title Plan\n', renderer);
  expect(gantt).toContain('cannot render');
  expect(await renderProblem(FLOW, undefined)).toBeUndefined();
  expect(await renderProblem(FLOW, renderer)).toBeUndefined();
});

test('render produces svg, ascii and png output', async () => {
  const renderer = (await loadRenderer())!;
  const svg = await render(FLOW, parseArgs(['--input', 'x.mmd']), renderer);
  expect(String(svg).startsWith('<svg')).toBe(true);

  const ascii = String(await render(FLOW, parseArgs(['--input', 'x.mmd', '--format', 'ascii']), renderer));
  expect(/[┌┐└┘│─]|A/.test(ascii)).toBe(true);

  const png = (await render(FLOW, parseArgs(['--input', 'x.mmd', '--format', 'png']), renderer)) as Buffer;
  expect(Buffer.isBuffer(png)).toBe(true);
  expect([...png.subarray(0, 4)]).toEqual([0x89, 0x50, 0x4e, 0x47]);
});

test('render rejects unknown themes, unparseable diagrams and bad PNG widths', async () => {
  const renderer = (await loadRenderer())!;
  await expect(render(FLOW, parseArgs(['--input', 'x.mmd', '--theme', 'no-such-theme']), renderer)).rejects.toThrow('unknown theme');
  await expect(render(BAD_TYPE, parseArgs(['--input', 'x.mmd']), renderer)).rejects.toThrow('does not parse');
  await expect(render(FLOW, parseArgs(['--input', 'x.mmd', '--format', 'png', '--width', '50']), renderer)).rejects.toThrow();
});

test('readSource selects a Markdown block by --block', () => withTmp('mmd-block-', (dir) => {
  const file = join(dir, 'doc.md');
  writeFileSync(file, '```mermaid\nflowchart LR\n    A --> B\n```\n\n```mermaid\nsequenceDiagram\n    A->>B: hi\n```\n');
  expect(readSource(parseArgs(['--input', file, '--block', '2']))).toBe('sequenceDiagram\n    A->>B: hi\n');
  expect(() => readSource(parseArgs(['--input', file, '--block', '5']))).toThrow('does not exist');
}));

test('parseArgs rejects unknown options, missing input and bad formats', () => {
  expect(() => parseArgs(['--input', 'x.mmd', '--bogus'])).toThrow('unknown option');
  expect(() => parseArgs(['--format', 'svg'])).toThrow('--input is required');
  expect(() => parseArgs(['--input', 'x.mmd', '--format', 'pdf'])).toThrow('unsupported format');
  expect(parseArgs(['--input', 'x.mmd']).format).toBe('svg');
});

test('outputPath maps PNG next to the input and leaves ascii on stdout', () => {
  expect(outputPath(parseArgs(['--input', 'docs/a.mmd', '--format', 'png']))).toBe('docs/a.png');
  expect(outputPath(parseArgs(['--input', 'docs/a.md', '--format', 'png']))).toBe('docs/a.md.png');
  expect(outputPath(parseArgs(['--input', 'docs/a.mmd', '--format', 'ascii']))).toBeUndefined();
});

test('check CLI reports errors with file and line, and passes good files', () => withTmp('mmd-check-', (dir) => {
  const bad = join(dir, 'bad.mmd');
  const good = join(dir, 'good.mmd');
  const gantt = join(dir, 'gantt.mmd');
  writeFileSync(bad, BAD_TYPE);
  writeFileSync(good, FLOW);
  writeFileSync(gantt, 'gantt\n    title Plan\n');
  const check = (...args: string[]) => spawnSync(NODE, [join(SCRIPTS, 'check.mjs'), ...args], { cwd: ROOT, encoding: 'utf8' });

  const failed = check(bad);
  expect(failed.status).toBe(1);
  expect(failed.stdout).toContain('error');
  expect(failed.stdout).toContain(`${bad}:1:`);

  const passed = check(good);
  expect(passed.status).toBe(0);
  expect(passed.stdout).toContain('ok:');

  const warn = check(gantt);
  expect(warn.status).toBe(0);
  expect(warn.stdout).toContain('warning');
  expect(check('--strict', gantt).status).toBe(1);
}));

test('checkFiles maps Markdown block errors to the file line', () => withTmp('mmd-md-', async (dir) => {
  const file = join(dir, 'doc.md');
  writeFileSync(file, '# T\n\n```mermaid\nflowchart LR\n    subgraph S\n```\n');
  const { errors } = await checkFiles([file], undefined);
  expect(errors).toEqual([`${file}:5: \`subgraph\` without a closing \`end\``]);
}));

test('themeRows lists vercel-dark with string colors', async () => {
  const renderer = (await loadRenderer())!;
  const rows = themeRows(renderer.THEMES);
  expect(rows.map((r) => r.name)).toContain('vercel-dark');
  for (const row of rows) {
    expect(typeof row.bg).toBe('string');
    expect(typeof row.fg).toBe('string');
  }
});

test('renderDirectory writes valid diagrams, reports failures and skips existing outputs', () => withTmp('mmd-batch-', async (dir) => {
  const input = join(dir, 'in');
  const output = join(dir, 'out');
  mkdirSync(input);
  writeFileSync(join(input, 'good.mmd'), FLOW);
  writeFileSync(join(input, 'bad.mmd'), BAD_TYPE);
  const renderer = (await loadRenderer())!;
  const opts = parseArgs(['--input', input]);

  const first = await renderDirectory({ inputDir: input, outputDir: output, opts }, renderer);
  expect(first.written).toEqual(['good.mmd']);
  expect(first.failed).toHaveLength(1);
  expect(first.failed[0].startsWith('bad.mmd:')).toBe(true);
  expect(existsSync(join(output, 'good.svg'))).toBe(true);

  const second = await renderDirectory({ inputDir: input, outputDir: output, opts }, renderer);
  expect(second.skipped).toEqual(['good.mmd']);
  expect(second.written).toEqual([]);

  const forced = await renderDirectory({ inputDir: input, outputDir: output, force: true, opts }, renderer);
  expect(forced.written).toEqual(['good.mmd']);
}));

test('themes.mjs runs as an entry point through a symlink-safe main guard', () => {
  const result = spawnSync(NODE, [join(SCRIPTS, 'themes.mjs')], { cwd: ROOT, encoding: 'utf8' });
  expect(result.status).toBe(0);
  expect(result.stdout).toContain('themes.');
});
