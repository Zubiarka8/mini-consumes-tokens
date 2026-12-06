import $ from 'jquery';
import './plugins/stepper.js';
import './plugins/highlight.js';
import { bindCart } from './ui/cart.js';

$(() => {
  bindCart($('#cart')).then(() => {
    $('#cart input.qty').stepper({ max: 10 });
  });
});
