import { createApp } from './app.js';

createApp(new URL('../views', import.meta.url).pathname).listen(3000);
