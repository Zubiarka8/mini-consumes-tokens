import { Router } from 'express';
import { findOrder, listOrders, orderTotal } from '../services/orders.js';
import { ordersCsv, receiptHtml } from '../mail/render.js';

export function ordersRouter(viewsDir) {
  const router = Router();

  router.get('/', async (req, res) => {
    const orders = await listOrders();
    res.render('orders/list', { orders, totals: orders.map(orderTotal) });
  });

  router.get('/export.csv', async (req, res) => {
    res.type('text/csv').send(ordersCsv({ orders: await listOrders() }));
  });

  router.get('/:id/receipt', async (req, res) => {
    const order = await findOrder(Number(req.params.id));
    if (!order) return res.status(404).render('orders/missing');
    res.send(await receiptHtml(viewsDir, order));
  });

  return router;
}
