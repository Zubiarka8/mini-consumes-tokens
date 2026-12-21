<#import "layout.ftl" as l>
<@l.page title="Orders">
<h1 class="h3 mb-3">Your orders</h1>
<#if orders?has_content>
<div class="table-responsive"><table class="table"><thead><tr><th scope="col">Order</th><th scope="col">Placed</th><th scope="col">Status</th><th scope="col">Total</th></tr></thead>
<tbody><#list orders as o><tr><td><a href="/orders/${o.id}">#${o.id}</a></td><td>${o.placedAt?substring(0, 10)}</td><td>${o.status}</td><td>${o.total}</td></tr></#list></tbody></table></div>
<#else><p class="alert alert-info">No orders yet.</p></#if>
</@l.page>
