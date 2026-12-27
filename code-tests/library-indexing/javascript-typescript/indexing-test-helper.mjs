import { execFileSync } from 'node:child_process';
import { strict as assert } from 'node:assert';
import { cpSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join } from 'node:path';
import { fileURLToPath } from 'node:url';

// Indexes the project once and returns a function that runs one tool on it.
export function indexProject(projectUrl, project = fileURLToPath(new URL('.', projectUrl))) {
  const cli = process.env.MCT_CLI || fileURLToPath(new URL('../../../target/debug/mct-cli', import.meta.url));
  const run = (...args) => execFileSync(cli, ['--root', project, ...args], { encoding: 'utf8' });
  run('init');
  return (name, args) => run('call', '--tool', name, '--args', JSON.stringify(args));
}

// Same, on a temporary copy without installed packages or local databases, so nothing is
// written into the checkout. The folder name is kept.
export function indexCopy(projectUrl) {
  const project = fileURLToPath(new URL('.', projectUrl));
  const parent = mkdtempSync(join(tmpdir(), 'mct-example-'));
  process.on('exit', () => rmSync(parent, { recursive: true, force: true }));
  const copy = join(parent, basename(project));
  const skip = new Set(['node_modules', '.mct-index', 'data']);
  cpSync(project, copy, {
    recursive: true,
    filter: (source) => source === project || !skip.has(basename(source)),
  });
  return indexProject(projectUrl, copy);
}

export function checkIndex(projectUrl, tool, args, expected, source, target) {
  const call = indexProject(projectUrl);
  assert.ok(call(tool, args).includes(expected), `Expected ${expected}`);
  const edge = `${source},${target},1`;
  assert.ok(call('get_dependency_graph', { module: source }).includes(edge), `Expected ${edge}`);
}
