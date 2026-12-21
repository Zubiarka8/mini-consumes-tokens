<script>
  import CouponForm from "#lib/components/CouponForm.svelte";
  import FormAlert from "#lib/components/FormAlert.svelte";
  let { data, form } = $props();
</script>

<svelte:head>
  <title>Edit {data.coupon.code} · Admin · Fieldnote Supply</title>
</svelte:head>
<nav
  aria-label="Breadcrumb"
  class="mb-4 text-sm"
>
  <a href="/admin">Admin</a>
  /
  <a href="/admin/coupons">Coupons</a>
  / {data.coupon.code}
</nav>
<section class="panel mx-auto max-w-2xl space-y-4">
  <h1>Edit {data.coupon.code}</h1>
  <p class="text-sm text-muted-foreground">
    Changes apply to future checkouts; placed orders keep the discount they were
    charged.
  </p>
  <FormAlert {form} />
  <CouponForm
    values={form?.values ?? data.values}
    fields={form?.fields ?? {}}
  />
</section>
