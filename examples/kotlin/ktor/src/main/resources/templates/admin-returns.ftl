<#import "layout.ftl" as l>
<@l.page title="Admin returns">
<h1 class="h3 mb-3">Pending returns</h1>
<@l.summary/>
<#if returns?has_content>
<div class="table-responsive"><table class="table align-middle"><thead><tr><th scope="col">Return</th><th scope="col">Order</th><th scope="col">Items</th><th scope="col">Refund</th><th scope="col">Decision</th></tr></thead>
<tbody><#list returns as r><tr><td>#${r.id}</td><td><a href="/orders/${r.orderId}">#${r.orderId}</a></td><td><#list r.lines as rl>${rl.quantity} × ${rl.productName}<#sep>, </#list></td><td>${r.refund}</td>
<td class="d-flex gap-2"><form method="post" action="/admin/returns/${r.id}/approve"><@l.csrf/><button class="btn btn-sm btn-primary">Approve</button></form>
<form method="post" action="/admin/returns/${r.id}/reject"><@l.csrf/><button class="btn btn-sm btn-outline-danger">Reject</button></form></td></tr></#list></tbody></table></div>
<#else><p class="alert alert-info">No returns are waiting.</p></#if>
</@l.page>
