import { test } from 'node:test';
import { checkIndex } from '../indexing-test-helper.mjs';

test('astro indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "find_references", {"symbol": "Greeting"}, ",renders,Greeting,1,resolved,", "src/pages/products.astro", "src/components/ProductCard.astro");
});
