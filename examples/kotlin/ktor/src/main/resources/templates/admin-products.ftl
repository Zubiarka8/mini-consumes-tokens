<#import "layout.ftl" as l>
<@l.page title="Admin products">
<h1 class="h3 mb-3">Products</h1>
<form method="get" action="/admin/products" class="row g-2 mb-3"><div class="col-8 col-md-5"><label class="form-label" for="q">Name</label><input class="form-control" id="q" name="q" value="${q}"></div><div class="col-4 col-md-3 d-flex align-items-end"><button class="btn btn-primary">Search</button></div></form>
<div class="table-responsive"><table class="table align-middle"><thead><tr><th scope="col">Product</th><th scope="col">Stock</th><th scope="col">Restock</th></tr></thead>
<tbody><#list products as p><tr><td>${p.name}</td><td>${p.stock}</td>
<td><form method="post" action="/admin/products/${p.id}/restock" class="d-flex gap-2"><@l.csrf/><label class="visually-hidden" for="restock-${p.id}">Quantity</label><input class="form-control quantity-input" id="restock-${p.id}" name="quantity" type="number" min="1" value="10"><button class="btn btn-sm btn-outline-primary">Add</button></form></td></tr></#list></tbody></table></div>
</@l.page>
