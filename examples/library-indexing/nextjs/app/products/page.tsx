import ProductCard from '../../components/ProductCard';
import { listProducts } from '../../lib/products';
export default function ProductsPage() { return <main>{listProducts().map(product => <ProductCard key={product.id} product={product} />)}</main>; }
