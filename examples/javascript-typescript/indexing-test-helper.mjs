import { execFileSync } from 'node:child_process';
import { strict as assert } from 'node:assert';
import { cpSync, mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

// Dependencies, framework output and local databases are not example source. Plain names such as
// `build` and `data` stay: several examples keep tracked source in folders with those names.
const SKIP_DIRS = new Set([
  'node_modules', '.mct-index', '.next', '.nuxt', '.output', '.svelte-kit', '.astro', '.angular', '.vite',
]);
const SKIP_FILE = /\.(db|sqlite|sqlite3)(-wal|-shm|-journal)?$|\.tsbuildinfo$/;

export function stageProject(project) {
  const parent = mkdtempSync(join(tmpdir(), 'mct-example-'));
  // Keep the folder name: some fixtures resolve paths or packages by it.
  const copy = join(parent, basename(project));
  cpSync(project, copy, {
    recursive: true,
    filter: (source) => {
      const parts = relative(project, source).split(sep);
      if (parts[0] === 'dist') return false;
      return !parts.some((part) => SKIP_DIRS.has(part)) && !SKIP_FILE.test(source);
    },
  });
  process.on('exit', () => rmSync(parent, { recursive: true, force: true }));
  return copy;
}

// Indexes a disposable copy of the project once and returns a function that runs one tool on it,
// so tests never write an index into the checkout.
export function indexProject(projectUrl) {
  const project = stageProject(fileURLToPath(new URL('.', projectUrl)));
  const cli = process.env.MCT_CLI || fileURLToPath(new URL('../../target/debug/mct-cli', import.meta.url));
  const run = (...args) => execFileSync(cli, ['--root', project, ...args], { encoding: 'utf8' });
  run('init');
  return (name, args) => run('call', '--tool', name, '--args', JSON.stringify(args));
}

export function checkIndex(projectUrl, tool, args, expected, source, target) {
  const call = indexProject(projectUrl);
  assert.ok(call(tool, args).includes(expected), `Expected ${expected}`);
  const edge = `${source},${target},1`;
  assert.ok(call('get_dependency_graph', { module: source }).includes(edge), `Expected ${edge}`);
}
