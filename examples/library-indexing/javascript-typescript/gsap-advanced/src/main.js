import { mountPage } from './ui/page.js';

const cleanup = mountPage(document.querySelector('#app'));
window.addEventListener('pagehide', cleanup);
