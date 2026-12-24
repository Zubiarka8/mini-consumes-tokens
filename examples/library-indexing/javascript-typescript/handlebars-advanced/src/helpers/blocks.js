function isOverdue(invoice) {
  return invoice.paid === false && invoice.due < invoice.today;
}

// A block helper: `options.fn` renders the block, `options.inverse` the `{{else}}`.
export function ifOverdue(invoice, options) {
  return isOverdue(invoice) ? options.fn(this) : options.inverse(this);
}

// Hash arguments arrive in `options.hash`; the result is marked safe after escaping.
export function makeLink(hb) {
  return function link(text, options) {
    const href = hb.Utils.escapeExpression(options.hash.href);
    return new hb.SafeString(`<a href="${href}">${hb.Utils.escapeExpression(text)}</a>`);
  };
}
