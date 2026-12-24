import { defineStore } from 'pinia';
import { filterProducts, listProducts } from '../services/productsApi';
import { addToCart, cartTotal } from '../utils/cart';

export const useProducts = defineStore('products', {
  state: () => ({ items: listProducts(), query: '', cart: [] }),
  getters: {
    filteredItems: state => filterProducts(state.items, state.query),
    total: state => cartTotal(state.cart),
  },
  actions: {
    add(product) { this.cart = addToCart(this.cart, product); },
  },
});
