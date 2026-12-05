import { summarize } from './app.js';
import { listProducts } from './services/products.js';
import { inventoryReport } from './reports/inventory.js';
import { renderCount } from './ui/render.js';
const products = listProducts();
document.getElementById('output').textContent = summarize(products).join(', ');
document.getElementById('output').dataset.categories = String(Object.keys(inventoryReport(products)).length);
renderCount(products);
