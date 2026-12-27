import { test } from 'node:test';
import { checkIndex } from '../indexing-test-helper.mjs';

test('react indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "find_references", {"symbol": "CounterLabel"}, ",renders,CounterLabel,1,resolved,", "src/main.jsx", "src/App.jsx");
});
