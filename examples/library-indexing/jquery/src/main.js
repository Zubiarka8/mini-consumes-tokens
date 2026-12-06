import $ from 'jquery';
import { selectItem } from './app.js';
import { filterProducts, listProducts } from './services/products.js';
import { renderProducts } from './ui/render.js';

$(function () {
  const products = listProducts();
  renderProducts(products);
  $('#search').on('input', function () { renderProducts(filterProducts(products, $(this).val())); });
  $('#load').on('click', selectItem);
});
