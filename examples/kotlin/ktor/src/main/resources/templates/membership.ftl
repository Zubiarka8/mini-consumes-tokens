<#import "layout.ftl" as l>
<@l.page title="Membership">
<h1 class="h3 mb-3">Membership</h1>
<div class="row row-cols-1 row-cols-md-2 g-3 mb-4"><#list plans as p>
  <div class="col"><div class="card h-100"><div class="card-body">
    <h2 class="h5">${p.name}</h2><p class="mb-1">${p.fee} a month</p>
    <p class="mb-0">${p.discountPercent}% off every order<#if p.freeShipping>, free shipping</#if>.</p>
    <#if user?? && user.plan?? && user.plan.id == p.id><span class="badge text-bg-success mt-2">Your plan</span></#if>
  </div></div></div></#list></div>
<#if user??>
<div class="form-narrow">
  <h2 class="h5">Join or change plan</h2>
  <@l.summary/>
  <form method="post" action="/membership/join" novalidate data-validate>
    <@l.csrf/>
    <div class="mb-3"><label class="form-label" for="plan">Plan</label>
      <select class="form-select" id="plan" name="plan"><#list plans as p><option value="${p.code}"<#if ((values.plan)!"") == p.code> selected</#if>>${p.name}</option></#list></select></div>
    <@l.field name="card" label="Card number (simulated)" rule="card" noun="a card number" mode="numeric" autocomplete="off"/>
    <button class="btn btn-primary">Pay and join</button>
  </form>
  <p class="text-body-secondary mt-2">Test cards: 4242 4242 4242 4242 succeeds, 4000 0000 0000 0002 is declined.</p>
</div>
<#else><p><a href="/login">Log in</a> to join.</p></#if>
</@l.page>
