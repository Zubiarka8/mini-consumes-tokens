import $ from 'jquery';
import { cartTotal, formatTotal } from './format.js';
import { loadCart, saveQuantity, wait } from '../services/cart-api.js';

function renderItems($root, items) {
  const rows = items.map((item) => $('<li>').attr('data-id', item.id).text(item.name));
  $root.find('ul').empty().append(rows);
  $root.find('.total').text(formatTotal(cartTotal(items)));
}

function onQuantityChange(event) {
  const $input = $(event.currentTarget);
  saveQuantity($input.closest('li').data('id'), Number($input.val()))
    .done(() => $input.highlight())
    .fail(() => $input.addClass('error'));
}

export function bindCart($root) {
  $root.on('change', 'input.qty', onQuantityChange);
  return loadCart().then((items) => {
    renderItems($root, items);
    return wait(200);
  });
}
