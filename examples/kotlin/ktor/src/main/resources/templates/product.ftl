<#import "layout.ftl" as l>
<@l.page title=product.name>
<@l.summary/>
<div class="row g-4">
  <div class="col-12 col-md-6">
    <#if product.images?has_content>
      <div class="row row-cols-1 row-cols-sm-2 g-2"><#list product.images as img><div class="col"><img class="product-img" src="${img.path}" alt="${img.altText}" data-fallback="/img/placeholder.svg"></div></#list></div>
    <#else><@l.photo product/></#if>
  </div>
  <div class="col-12 col-md-6 d-flex flex-column gap-3">
    <h1 class="h3 mb-0">${product.name}</h1>
    <p class="text-body-secondary mb-0">${product.categoryName}</p>
    <p class="fs-4 fw-semibold mb-0">${product.price}</p>
    <p>${product.description}</p>
    <p class="mb-0"><#if product.stock gt 0>${product.stock} in stock<#else>Out of stock</#if> <@l.badges product/></p>
    <@l.addToCart product/>
    <div><@l.favorite product/></div>
  </div>
</div>
</@l.page>
