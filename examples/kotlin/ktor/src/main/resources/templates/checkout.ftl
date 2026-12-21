<#import "layout.ftl" as l>
<@l.page title="Checkout">
<h1 class="h3 mb-3">Checkout</h1>
<div class="row g-4">
  <div class="col-12 col-lg-6">
    <h2 class="h5">Order</h2>
    <ul class="list-group mb-3"><#list lines as line><li class="list-group-item d-flex justify-content-between"><span>${line.quantity} × ${line.product.name}</span><span>${line.total}</span></li></#list></ul>
    <dl class="row summary-list"><dt class="col-6">Subtotal</dt><dd class="col-6">${quote.subtotal}</dd><dt class="col-6">Discounts</dt><dd class="col-6">${quote.discount}</dd><dt class="col-6">Shipping</dt><dd class="col-6">${quote.shipping}</dd><dt class="col-6">Total</dt><dd class="col-6 fw-semibold">${quote.total}</dd></dl>
  </div>
  <div class="col-12 col-lg-6 form-narrow">
    <@l.summary/>
    <form method="post" action="/checkout" novalidate data-validate>
      <@l.csrf/><input type="hidden" name="key" value="${values.key}">
      <div class="mb-3"><label class="form-label" for="addressId">Ship to</label>
        <select class="form-select" id="addressId" name="addressId"><#list addresses as a><option value="${a.id}"<#if ((values.addressId)!"") == a.id?c || (!(values.addressId)?has_content && a.primary)> selected</#if>>${a.oneLine}</option></#list></select></div>
      <@l.field name="couponCode" label="Coupon code (optional)" rule="" noun="a coupon code"/>
      <@l.field name="card" label="Card number (simulated)" rule="card" noun="a card number" mode="numeric"/>
      <button class="btn btn-primary">Pay ${quote.total}</button>
    </form>
  </div>
</div>
</@l.page>
