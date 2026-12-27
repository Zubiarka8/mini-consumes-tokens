import { Router } from 'express';
import { buildReceipt } from '../mail/receipt.js';

const router = Router();

router.post('/:id/receipt', (req, res) => {
  const order = { id: req.params.id, lines: req.body?.lines ?? [] };
  res.type('html').send(buildReceipt(order));
});

export default router;
