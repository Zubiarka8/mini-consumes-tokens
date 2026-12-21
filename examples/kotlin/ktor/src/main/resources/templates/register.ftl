<#import "layout.ftl" as l>
<@l.page title="Register">
<div class="form-narrow">
  <h1 class="h3 mb-3">Create an account</h1>
  <@l.summary/>
  <form method="post" action="/register" novalidate data-validate>
    <@l.csrf/>
    <@l.field name="name" label="Name" rule="required" noun="your name" autocomplete="name"/>
    <@l.field name="email" label="Email" type="email" rule="email" noun="your email address" mode="email" autocomplete="username"/>
    <@l.field name="password" label="Password (8 to 64 digits)" type="password" rule="password" noun="a password" mode="numeric" autocomplete="new-password"/>
    <@l.field name="confirm" label="Confirm password" type="password" rule="" match="password" noun="the password again" mode="numeric" autocomplete="new-password"/>
    <button class="btn btn-primary">Register</button>
  </form>
</div>
</@l.page>
