import { test } from 'node:test';
import { checkIndex } from '../indexing-test-helper.mjs';

test('vue indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "find_references", {"symbol": "increment"}, ",references,increment,1,resolved,", "src/main.js", "src/App.vue");
});
