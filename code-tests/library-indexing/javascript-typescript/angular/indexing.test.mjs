import { test } from 'node:test';
import { checkIndex } from '../indexing-test-helper.mjs';

test('angular indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "get_dependency_graph", {"module": "src/counter.component.ts"}, "src/counter.component.html", "src/main.ts", "src/app/app.component.ts");
});
