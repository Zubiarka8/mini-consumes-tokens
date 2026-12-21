<#macro page title="Storefront">
<!DOCTYPE html>
<html lang="en" class="no-js">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>${title} - Ktor Storefront</title>
  <script>document.documentElement.classList.remove('no-js')</script>
  <link rel="stylesheet" href="/vendor/bootstrap-5.3.9/bootstrap.min.css">
  <link rel="stylesheet" href="/css/store.css">
  <script src="/js/store.js" defer></script>
</head>
<body>
<nav class="navbar navbar-expand-lg navbar-dark bg-dark mb-4">
  <div class="container page">
    <a class="navbar-brand" href="/">Ktor Storefront</a>
    <button class="navbar-toggler" type="button" aria-controls="nav" aria-expanded="false" aria-label="Toggle navigation"><span class="navbar-toggler-icon"></span></button>
    <div class="collapse navbar-collapse" id="nav">
      <ul class="navbar-nav me-auto">
        <li class="nav-item"><a class="nav-link" href="/">Catalog</a></li>
        <li class="nav-item"><a class="nav-link" href="/membership">Membership</a></li>
        <li class="nav-item"><a class="nav-link" href="/cart">Cart (${cartCount})</a></li>
        <#if user??>
          <li class="nav-item"><a class="nav-link" href="/favorites">Favorites</a></li>
          <li class="nav-item"><a class="nav-link" href="/orders">Orders</a></li>
          <#if user.staff><li class="nav-item"><a class="nav-link" href="/admin/orders">Admin</a></li></#if>
        </#if>
      </ul>
      <ul class="navbar-nav">
        <#if user??>
          <li class="nav-item"><a class="nav-link" href="/profile">${user.name}</a></li>
          <li class="nav-item"><form method="post" action="/logout"><@csrf/><button class="btn btn-outline-light btn-sm mt-1">Log out</button></form></li>
        <#else>
          <li class="nav-item"><a class="nav-link" href="/login">Log in</a></li>
          <li class="nav-item"><a class="nav-link" href="/register">Register</a></li>
        </#if>
      </ul>
    </div>
  </div>
</nav>
<main class="container page pb-5">
  <#if status?has_content><div class="alert alert-success" role="status">${status}</div></#if>
  <#if error?has_content><div class="alert alert-danger" role="alert">${error}</div></#if>
  <#nested>
</main>
</body>
</html>
</#macro>

<#macro csrf><input type="hidden" name="_csrf" value="${csrfToken}"></#macro>

<#-- Server-side twin of the browser summary: store.js fills and clears the same element. -->
<#macro summary>
<div id="form-summary" role="alert" class="alert alert-danger"<#if !errors?has_content> hidden</#if>>
  <p class="mb-1">Please fix the following:</p>
  <ul class="mb-0"><#list errors as key, message><li data-for="${key}">${message}</li></#list></ul>
</div>
</#macro>

<#macro field name label type="text" rule="required" noun="a value" match="" mode="" autocomplete="off">
<#local message = (errors[name])!"">
<#local kept = (values[name])!"">
<div class="mb-3">
  <label for="${name}" class="form-label">${label}</label>
  <input id="${name}" name="${name}" type="${type}" <#if type != "password">value="${kept}"</#if> class="form-control<#if message?has_content> is-invalid</#if>"
         data-rule="${rule}" data-noun="${noun}"<#if match?has_content> data-match="${match}"</#if><#if mode?has_content> inputmode="${mode}"</#if>
         aria-describedby="${name}-error"<#if message?has_content> aria-invalid="true"</#if> autocomplete="${autocomplete}">
  <div id="${name}-error" class="field-error invalid-feedback<#if message?has_content> d-block</#if>"<#if !message?has_content> hidden</#if>>${message}</div>
</div>
</#macro>

<#macro photo p><img class="product-img" src="${p.primary.path}" alt="${p.primary.altText}" data-fallback="/img/placeholder.svg" loading="lazy"></#macro>

<#macro addToCart p>
<#local key = "qty-${p.id?c}">
<#local message = (errors[key])!"">
<#local kept = "1">
<#if ((values.productId)!"") == p.id?c><#local kept = (values[key])!"1"></#if>
<form method="post" action="/cart/add" novalidate data-validate>
  <@csrf/><input type="hidden" name="productId" value="${p.id}"><input type="hidden" name="next" value="${uri}">
  <div class="d-flex flex-wrap gap-2 align-items-center">
    <label class="visually-hidden" for="${key}">Quantity</label>
    <input type="text" inputmode="numeric" value="${kept}" name="quantity" id="${key}" class="form-control quantity-input<#if message?has_content> is-invalid</#if>" data-rule="quantity"
           aria-describedby="${key}-error"<#if message?has_content> aria-invalid="true"</#if><#if p.stock == 0> disabled</#if>>
    <button class="btn btn-primary"<#if p.stock == 0> disabled</#if>><#if p.stock == 0>Out of stock<#else>Add to cart</#if></button>
    <#-- The slot follows the input as a sibling, so Bootstrap's .is-invalid ~ .invalid-feedback shows it. -->
    <div id="${key}-error" class="field-error invalid-feedback w-100<#if message?has_content> d-block</#if>"<#if !message?has_content> hidden</#if>>${message}</div>
  </div>
</form>
</#macro>

<#macro favorite p>
<#if !user??>
  <a class="btn btn-sm btn-outline-secondary" href="/login">Log in to save favorites</a>
<#elseif favorites?seq_contains(p.id)>
  <form method="post" action="/favorites/${p.id}/remove"><@csrf/><input type="hidden" name="next" value="${uri}"><button class="btn btn-sm btn-outline-secondary">Remove from favorites</button></form>
<#else>
  <form method="post" action="/favorites/${p.id}"><@csrf/><input type="hidden" name="next" value="${uri}"><button class="btn btn-sm btn-outline-secondary">Add to favorites</button></form>
</#if>
</#macro>

<#macro badges p>
<#if p.membersOnly><span class="badge text-bg-warning">Members only</span></#if>
<#if p.stock == 0> <span class="badge text-bg-secondary">Out of stock</span></#if>
</#macro>

<#macro card p>
<div class="card h-100">
  <a href="/products/${p.slug}"><@photo p/></a>
  <div class="card-body d-flex flex-column gap-2">
    <h2 class="h5 card-title mb-0"><a class="text-decoration-none" href="/products/${p.slug}">${p.name}</a></h2>
    <p class="mb-0 fw-semibold">${p.price}</p>
    <p class="text-body-secondary mb-0">${p.shortDescription}</p>
    <p class="mb-0"><@badges p/></p>
    <div class="mt-auto d-flex flex-column gap-2"><@addToCart p/><@favorite p/></div>
  </div>
</div>
</#macro>

<#macro cards products>
<@summary/>
<#if products?has_content>
<div class="row row-cols-1 row-cols-md-2 row-cols-lg-3 g-3"><#list products as p><div class="col"><@card p/></div></#list></div>
<#else>
<p class="alert alert-info">No products to show.</p>
</#if>
</#macro>
