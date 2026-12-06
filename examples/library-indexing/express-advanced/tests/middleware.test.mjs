import { test } from 'node:test';
import assert from 'node:assert/strict';
import { validateBody } from '../src/http/middleware/validate.js';
import { errorHandler } from '../src/http/middleware/errors.js';
import { ValidationError } from '../src/http/errors.js';

function fakeRes() {
  return {
    headersSent: false,
    statusCode: 200,
    body: undefined,
    status(code) { this.statusCode = code; return this; },
    json(body) { this.body = body; return this; },
  };
}

test('validateBody passes a ValidationError that the error handler maps to 422', () => {
  let forwarded;
  validateBody({ name: 'string' })({ body: { name: 3 } }, fakeRes(), (err) => { forwarded = err; });
  assert.ok(forwarded instanceof ValidationError);

  const res = fakeRes();
  errorHandler(forwarded, {}, res, () => assert.fail('must not delegate'));
  assert.equal(res.statusCode, 422);
  assert.deepEqual(res.body.details, ['name must be a string']);
});

test('unknown errors become a 500 without leaking the message', () => {
  const res = fakeRes();
  errorHandler(new Error('db password wrong'), {}, res, () => {});
  assert.equal(res.statusCode, 500);
  assert.equal(res.body.error, 'internal error');
});
