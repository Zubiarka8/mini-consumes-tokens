<script>
  import ProductCard from '../../../lib/components/ProductCard.svelte';

  let { data } = $props();
</script>

<h1>{data.product.name}</h1>
<ProductCard product={data.product} />
