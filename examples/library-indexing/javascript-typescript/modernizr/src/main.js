import { registerFeatures } from './app.js';
import { registerCatalogueTests, selectCatalogueMode } from './features/capabilities.js';
import { listProducts } from './services/products.js';
import { renderCount } from './ui/render.js';
registerFeatures();
registerCatalogueTests(Modernizr, document);
document.getElementById('output').dataset.mode = selectCatalogueMode(Modernizr);
renderCount(listProducts());
