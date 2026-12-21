<#import "layout.ftl" as l>
<@l.page title="Cart">
<h1 class="h3 mb-3">Your cart</h1>
<#if lines?has_content>
<div class="table-responsive"><table class="table align-middle">
  <thead><tr><th scope="col">Product</th><th scope="col">Price</th><th scope="col">Quantity</th><th scope="col">Total</th><th scope="col"><span class="visually-hidden">Remove</span></th></tr></thead>
  <tbody><#list lines as line><tr>
    <td><a href="/products/${line.product.slug}">${line.product.name}</a></td><td>${line.product.price}</td>
    <td><form method="post" action="/cart/update" class="d-flex gap-2"><@l.csrf/><input type="hidden" name="productId" value="${line.product.id}">
      <label class="visually-hidden" for="cart-qty-${line.product.id}">Quantity</label>
      <input class="form-control quantity-input" id="cart-qty-${line.product.id}" name="quantity" type="number" min="0" max="99" value="${line.quantity}"><button class="btn btn-outline-secondary btn-sm">Update</button></form></td>
    <td>${line.total}</td>
    <td><form method="post" action="/cart/remove"><@l.csrf/><input type="hidden" name="productId" value="${line.product.id}"><button class="btn btn-outline-danger btn-sm">Remove</button></form></td>
  </tr></#list></tbody>
</table></div>
<dl class="row summary-list"><dt class="col-6">Subtotal</dt><dd class="col-6">${quote.subtotal}</dd><dt class="col-6">Member discount</dt><dd class="col-6">${quote.discount}</dd><dt class="col-6">Shipping</dt><dd class="col-6">${quote.shipping}</dd><dt class="col-6">Total</dt><dd class="col-6 fw-semibold">${quote.total}</dd></dl>
<div class="d-flex gap-2 flex-wrap">
  <a class="btn btn-primary" href="/checkout">Check out</a>
  <form method="post" action="/cart/empty"><@l.csrf/><button class="btn btn-outline-secondary">Empty cart</button></form>
</div>
<#else><p class="alert alert-info">Your cart is empty. <a href="/">Browse the catalog</a>.</p></#if>
</@l.page>
