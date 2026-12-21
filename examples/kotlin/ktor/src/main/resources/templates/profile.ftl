<#import "layout.ftl" as l>
<@l.page title="Profile">
<h1 class="h3 mb-3">${user.name}</h1>
<p>${user.email} · ${user.role}<#if user.plan??> · ${user.plan.name} member</#if></p>
<h2 class="h5">Addresses</h2>
<#if addresses?has_content>
<ul class="list-group mb-4"><#list addresses as a>
  <li class="list-group-item d-flex justify-content-between align-items-center flex-wrap gap-2">
    <span>${a.oneLine}<#if a.primary> <span class="badge text-bg-primary">Default</span></#if></span>
    <#if !a.primary><form method="post" action="/profile/addresses/${a.id}/default"><@l.csrf/><button class="btn btn-sm btn-outline-secondary">Make default</button></form></#if>
  </li></#list></ul>
<#else><p class="alert alert-info">No addresses yet.</p></#if>
<div class="form-narrow">
  <h2 class="h5">Add an address</h2>
  <@l.summary/>
  <form method="post" action="/profile/addresses" novalidate data-validate>
    <@l.csrf/>
    <@l.field name="line1" label="Street address" noun="the street address" autocomplete="address-line1"/>
    <@l.field name="city" label="City" noun="the city" autocomplete="address-level2"/>
    <@l.field name="postalCode" label="Postal code" noun="the postal code" autocomplete="postal-code"/>
    <button class="btn btn-primary">Add address</button>
  </form>
</div>
</@l.page>
