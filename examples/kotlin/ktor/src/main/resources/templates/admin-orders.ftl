<#import "layout.ftl" as l>
<@l.page title="Admin orders">
<h1 class="h3 mb-3">Orders</h1>
<@l.summary/>
<form method="get" action="/admin/orders" class="row g-2 mb-3">
  <div class="col-12 col-md-5"><label class="form-label" for="q">Email or order number</label><input class="form-control" id="q" name="q" value="${q}"></div>
  <div class="col-8 col-md-4"><label class="form-label" for="status">Status</label><select class="form-select" id="status" name="status"><option value="">Any</option><#list statuses as s><option<#if s == status> selected</#if>>${s}</option></#list></select></div>
  <div class="col-4 col-md-3 d-flex align-items-end"><button class="btn btn-primary">Filter</button></div>
</form>
<#if orders?has_content>
<div class="table-responsive"><table class="table align-middle"><thead><tr><th scope="col">Order</th><th scope="col">Customer</th><th scope="col">Status</th><th scope="col">Total</th><th scope="col">Action</th></tr></thead>
<tbody><#list orders as o><tr><td><a href="/orders/${o.id}">#${o.id}</a></td><td>${o.userEmail}</td><td>${o.status}</td><td>${o.total}</td>
<td><#if o.advanceable><form method="post" action="/admin/orders/${o.id}/advance"><@l.csrf/><button class="btn btn-sm btn-outline-primary">Advance</button></form><#else>-</#if></td></tr></#list></tbody></table></div>
<#else><p class="alert alert-info">No orders match.</p></#if>
</@l.page>
