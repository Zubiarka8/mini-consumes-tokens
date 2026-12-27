import $ from 'jquery';
export function renderCount(products) { $('#output').attr('data-count', products.length); }
export function renderProducts(products) {
  const list = $('#products').empty();
  products.forEach(product => $('<li>').addClass('item').text(product.name).appendTo(list));
  renderCount(products);
}
