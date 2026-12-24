import { listProducts } from '../../../lib/products';
export function GET() { return Response.json(listProducts()); }
