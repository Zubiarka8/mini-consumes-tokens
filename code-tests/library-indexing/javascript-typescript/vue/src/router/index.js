import { createRouter, createWebHistory } from 'vue-router';
import HomeView from '../views/HomeView.vue';
import ProductsView from '../views/ProductsView.vue';
export default createRouter({ history: createWebHistory(), routes: [{ path: '/', component: HomeView }, { path: '/products', component: ProductsView }] });
