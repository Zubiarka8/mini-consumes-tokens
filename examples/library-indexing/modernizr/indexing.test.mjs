import { test } from 'node:test';
import { checkIndex } from '../indexing-test-helper.mjs';

test('modernizr indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "find_calls", {"function": "registerFeatures"}, ",calls,addTest,1,external,", "src/main.js", "src/app.js");
});
