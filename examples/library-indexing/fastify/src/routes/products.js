import { createProduct, listProducts, showProduct } from '../handlers/products.js';
import { productBody, productParams } from '../schemas/product.js';

export default async function productRoutes(fastify) {
  fastify.get('/', listProducts);
  fastify.route({ method: 'GET', url: '/:id', schema: { params: productParams }, handler: showProduct });
  fastify.post('/', { schema: { body: productBody } }, createProduct);
}
