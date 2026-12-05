import { execFileSync } from 'node:child_process';
import { strict as assert } from 'node:assert';
import { fileURLToPath } from 'node:url';

export function checkIndex(projectUrl, tool, args, expected, source, target) {
  const project = fileURLToPath(new URL('.', projectUrl));
  const cli = process.env.MCT_CLI || fileURLToPath(new URL('../../target/debug/mct-cli', import.meta.url));
  const run = (...args) => execFileSync(cli, ['--root', project, ...args], { encoding: 'utf8' });
  const call = (name, args) => run('call', '--tool', name, '--args', JSON.stringify(args));
  run('init');
  assert.ok(call(tool, args).includes(expected), `Expected ${expected}`);
  const edge = `${source},${target},1`;
  assert.ok(call('get_dependency_graph', { module: source }).includes(edge), `Expected ${edge}`);
}
