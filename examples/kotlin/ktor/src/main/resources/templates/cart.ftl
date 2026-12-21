<#import "layout.ftl" as l>
<@l.page title="Cart">
<h1 class="h3 mb-3">Your cart</h1>
<@l.summary/>
<#if lines?has_content>
<div class="table-responsive"><table class="table align-middle">
  <thead><tr><th scope="col">Product</th><th scope="col">Price</th><th scope="col">Quantity</th><th scope="col">Total</th><th scope="col"><span class="visually-hidden">Remove</span></th></tr></thead>
  <tbody><#list lines as line><tr>
    <td><a href="/products/${line.product.slug}">${line.product.name}</a></td><td>${line.product.price}</td>
    <#assign qkey = "quantity-${line.product.id?c}"><#assign qmessage = (errors[qkey])!"">
    <td><form method="post" action="/cart/update" novalidate data-validate><@l.csrf/><input type="hidden" name="productId" value="${line.product.id}">
      <div class="d-flex flex-wrap gap-2">
        <label class="visually-hidden" for="${qkey}">Quantity of ${line.product.name}</label>
        <input class="form-control quantity-input<#if qmessage?has_content> is-invalid</#if>" id="${qkey}" name="quantity" type="text" inputmode="numeric" value="${(values[qkey])!line.quantity?c}" data-rule="quantity-zero"
               aria-describedby="${qkey}-error"<#if qmessage?has_content> aria-invalid="true"</#if>><button class="btn btn-outline-secondary btn-sm">Update</button>
        <div id="${qkey}-error" class="field-error invalid-feedback w-100<#if qmessage?has_content> d-block</#if>"<#if !qmessage?has_content> hidden</#if>>${qmessage}</div>
      </div></form></td>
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
