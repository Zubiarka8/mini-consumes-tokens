export default function ProductCard({ product, onAdd }) {
  return <article><h2>{product.name}</h2><p>{product.price}</p>
    <button type="button" onClick={() => onAdd(product)}>Add to cart</button>
  </article>;
}
