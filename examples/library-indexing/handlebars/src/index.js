import { products } from './data/products.js';
import { createRenderer } from './render.js';

const { renderCatalog } = createRenderer();
process.stdout.write(renderCatalog(products));
