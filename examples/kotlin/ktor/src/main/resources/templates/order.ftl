<#import "layout.ftl" as l>
<@l.page title="Order ${order.id}">
<h1 class="h3 mb-3">Order #${order.id}</h1>
<p>Status: <strong>${order.status}</strong><#if order.trackingNumber??> · Tracking ${order.trackingNumber}</#if> · Ship to ${order.shipTo}</p>
<div class="table-responsive"><table class="table"><thead><tr><th scope="col">Item</th><th scope="col">Price</th><th scope="col">Quantity</th><th scope="col">Returned</th></tr></thead>
<tbody><#list order.lines as line><tr><td>${line.productName}</td><td>${line.unitPrice}</td><td>${line.quantity}</td><td>${line.returnedQuantity}</td></tr></#list></tbody></table></div>
<dl class="row summary-list"><dt class="col-6">Subtotal</dt><dd class="col-6">${order.subtotal}</dd><dt class="col-6">Discounts</dt><dd class="col-6">${order.discount}</dd><dt class="col-6">Shipping</dt><dd class="col-6">${order.shipping}</dd><dt class="col-6">Total</dt><dd class="col-6">${order.total}</dd><dt class="col-6">Refunded</dt><dd class="col-6">${order.refunded}</dd></dl>
<h2 class="h5">Tracking</h2>
<ul><#list order.events as e><li>${e.occurredAt?substring(0, 16)} · ${e.note}</li></#list></ul>
<#if user.id == order.userId>
  <#if order.cancellable><form method="post" action="/orders/${order.id}/cancel" class="mb-4"><@l.csrf/><button class="btn btn-outline-danger">Cancel order</button></form></#if>
  <#if order.returnable>
  <div class="form-narrow"><h2 class="h5">Return items</h2>
    <@l.summary/>
    <form method="post" action="/orders/${order.id}/return" novalidate data-validate>
      <@l.csrf/>
      <#list order.lines as line><#if line.returnable gt 0>
      <div class="mb-3"><label class="form-label" for="qty-${line.id}">${line.productName} (up to ${line.returnable})</label>
        <input class="form-control quantity-input" id="qty-${line.id}" name="qty-${line.id}" inputmode="numeric" value="${(values["qty-" + line.id?c])!"0"}" data-rule="quantity-zero" aria-describedby="qty-${line.id}-error">
        <div id="qty-${line.id}-error" class="field-error invalid-feedback" hidden></div></div>
      </#if></#list>
      <button class="btn btn-primary">Request return</button>
    </form></div>
  </#if>
</#if>
<#if returns?has_content><h2 class="h5 mt-4">Returns</h2>
<ul><#list returns as r><li>Return #${r.id}: ${r.status}, refund ${r.refund} (<#list r.lines as rl>${rl.quantity} × ${rl.productName}<#sep>, </#list>)</li></#list></ul></#if>
</@l.page>
