import fp from 'fastify-plugin';
import { products } from '../data/products.js';
import { createCatalog } from '../services/catalog.js';

async function catalogPlugin(fastify) {
  fastify.decorate('catalog', createCatalog(products));
}

export default fp(catalogPlugin, { fastify: '5.x', name: 'catalog' });
