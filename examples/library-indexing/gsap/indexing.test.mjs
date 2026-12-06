import { test } from 'node:test';
import { checkIndex } from '../indexing-test-helper.mjs';

test('gsap indexing resolves its library usage and project imports', () => {
  checkIndex(import.meta.url, "find_calls", {"function": "animateCard"}, ",calls,to,1,external,", "src/main.js", "src/app.js");
});
