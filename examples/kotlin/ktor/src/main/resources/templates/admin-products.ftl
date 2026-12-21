<#import "layout.ftl" as l>
<@l.page title="Admin products">
<h1 class="h3 mb-3">Products</h1>
<@l.summary/>
<form method="get" action="/admin/products" class="row g-2 mb-3"><div class="col-8 col-md-5"><label class="form-label" for="q">Name</label><input class="form-control" id="q" name="q" value="${q}"></div><div class="col-4 col-md-3 d-flex align-items-end"><button class="btn btn-primary">Search</button></div></form>
<div class="table-responsive"><table class="table align-middle"><thead><tr><th scope="col">Product</th><th scope="col">Stock</th><th scope="col">Restock</th></tr></thead>
<tbody><#list products as p><tr><td>${p.name}</td><td>${p.stock}</td>
<#assign rkey = "restock-${p.id?c}"><#assign rmessage = (errors[rkey])!"">
<td><form method="post" action="/admin/products/${p.id}/restock"><@l.csrf/><div class="d-flex flex-wrap gap-2"><label class="visually-hidden" for="${rkey}">Quantity for ${p.name}</label>
<input class="form-control quantity-input<#if rmessage?has_content> is-invalid</#if>" id="${rkey}" name="quantity" type="text" inputmode="numeric" value="${(values[rkey])!"10"}" aria-describedby="${rkey}-error"<#if rmessage?has_content> aria-invalid="true"</#if>><button class="btn btn-sm btn-outline-primary">Add</button>
<div id="${rkey}-error" class="field-error invalid-feedback w-100<#if rmessage?has_content> d-block</#if>"<#if !rmessage?has_content> hidden</#if>>${rmessage}</div></div></form></td></tr></#list></tbody></table></div>
</@l.page>
