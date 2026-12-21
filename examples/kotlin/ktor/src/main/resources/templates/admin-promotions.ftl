<#import "layout.ftl" as l>
<@l.page title="Promotions">
<h1 class="h3 mb-3">Coupons and return policies</h1>
<div class="table-responsive"><table class="table"><thead><tr><th scope="col">Code</th><th scope="col">Kind</th><th scope="col">Value</th><th scope="col">Members only</th><th scope="col">Redemptions</th></tr></thead>
<tbody><#list coupons as c><tr><td>${c.code}</td><td>${c.kind}</td><td>${c.value}</td><td><#if c.membersOnly>Yes<#else>No</#if></td><td>${c.redemptions}</td></tr></#list></tbody></table></div>
<ul><#list policies as p><li>Version ${p.version}<#if p.active> (active)</#if>: ${p.summary}</li></#list></ul>
</@l.page>
