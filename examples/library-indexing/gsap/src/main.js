import { gsap } from 'gsap';
import { animateCard } from './app.js';
import { productTimeline } from './animations/catalog.js';
import { listProducts } from './services/products.js';
import { renderCount } from './ui/render.js';
const output = document.getElementById('output');
animateCard(output);
productTimeline(gsap, document.querySelectorAll('.product')).play();
renderCount(listProducts());
