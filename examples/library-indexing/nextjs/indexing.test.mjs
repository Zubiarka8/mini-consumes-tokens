import { test } from 'node:test';
import { checkIndex } from '../indexing-test-helper.mjs';

test('nextjs indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "find_dead_code", {"path": "app"}, "possible entry point (next.js, app-router-file-convention)", "app/products/page.tsx", "components/ProductCard.tsx");
});
