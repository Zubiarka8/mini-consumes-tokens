import express from 'express';
import { formatDate } from './services/orders.js';
import { ordersRouter } from './routes/orders.js';

export function createApp(viewsDir) {
  const app = express();
  app.set('views', viewsDir);
  app.set('view engine', 'ejs');
  app.locals.formatDate = formatDate;
  app.use('/orders', ordersRouter(viewsDir));
  return app;
}
