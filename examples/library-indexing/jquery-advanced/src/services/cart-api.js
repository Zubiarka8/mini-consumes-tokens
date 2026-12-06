import $ from 'jquery';

export function normalizeCart(payload) {
  return payload.items.map((item) => ({ ...item, quantity: item.quantity ?? 1 }));
}

export function loadCart() {
  return $.getJSON('/api/cart').then(normalizeCart);
}

export function saveQuantity(id, quantity) {
  return $.ajax({
    url: `/api/cart/${id}`,
    method: 'PATCH',
    contentType: 'application/json',
    data: JSON.stringify({ quantity }),
  });
}

export function wait(ms) {
  const deferred = $.Deferred();
  setTimeout(deferred.resolve, ms);
  return deferred.promise();
}
