<#import "layout.ftl" as l>
<@l.page title="Catalog">
<h1 class="h3 mb-3">Catalog</h1>
<form method="get" action="/" class="row g-2 mb-4" role="search">
  <div class="col-12 col-md-4"><label class="form-label" for="q">Search</label><input class="form-control" id="q" name="q" value="${q}" type="search"></div>
  <div class="col-6 col-md-3"><label class="form-label" for="category">Category</label>
    <select class="form-select" id="category" name="category"><option value="">All</option><#list categories as c><option value="${c.slug}"<#if c.slug == category> selected</#if>>${c.name}</option></#list></select></div>
  <div class="col-6 col-md-3"><label class="form-label" for="sort">Sort</label>
    <select class="form-select" id="sort" name="sort">
      <option value="">Name</option><option value="price-asc"<#if sort == "price-asc"> selected</#if>>Price, low to high</option><option value="price-desc"<#if sort == "price-desc"> selected</#if>>Price, high to low</option>
    </select></div>
  <div class="col-12 col-md-2 d-flex align-items-end gap-3">
    <div class="form-check"><input class="form-check-input" type="checkbox" id="inStock" name="inStock" value="1"<#if inStock> checked</#if>><label class="form-check-label" for="inStock">In stock</label></div>
    <button class="btn btn-primary">Filter</button>
  </div>
</form>
<@l.cards page.items/>
<#if page.pages gt 1>
<nav aria-label="Pages" class="mt-4"><ul class="pagination flex-wrap">
  <#list 1..page.pages as n><li class="page-item<#if n == page.page> active</#if>"><a class="page-link" href="/?page=${n}${filterQuery}"<#if n == page.page> aria-current="page"</#if>>${n}</a></li></#list>
</ul></nav>
</#if>
</@l.page>
