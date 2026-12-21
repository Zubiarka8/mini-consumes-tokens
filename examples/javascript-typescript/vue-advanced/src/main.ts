import { createApp } from 'vue';
import App from './App.vue';
import { router } from './router.ts';
import { cartKey, createCart } from './state/cart.ts';

createApp(App).use(router).provide(cartKey, createCart()).mount('#app');
