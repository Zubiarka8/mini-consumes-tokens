import { test } from 'node:test';
import { checkIndex } from '../indexing-test-helper.mjs';

test('jquery indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "find_references", {"symbol": "markSelected"}, ",calls,markSelected,1,ambiguous,", "src/main.js", "src/app.js");
});
