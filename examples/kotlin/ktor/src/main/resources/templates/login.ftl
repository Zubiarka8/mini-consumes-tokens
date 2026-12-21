<#import "layout.ftl" as l>
<@l.page title="Log in">
<div class="form-narrow">
  <h1 class="h3 mb-3">Log in</h1>
  <@l.summary/>
  <form method="post" action="/login" novalidate data-validate>
    <@l.csrf/><input type="hidden" name="returnUrl" value="${(values.returnUrl)!"/"}">
    <@l.field name="email" label="Email" type="email" rule="email" noun="your email address" mode="email" autocomplete="username"/>
    <@l.field name="password" label="Password" type="password" rule="login-password" noun="your password" mode="numeric" autocomplete="current-password"/>
    <button class="btn btn-primary">Log in</button>
  </form>
  <p class="mt-3">New here? <a href="/register">Create an account</a>.</p>
</div>
</@l.page>
