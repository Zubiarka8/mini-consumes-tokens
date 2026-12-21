<script>
  import { formatDate, formatPrice } from "#lib/format.js";
  import CouponForm from "#lib/components/CouponForm.svelte";
  import FormAlert from "#lib/components/FormAlert.svelte";

  let { data, form } = $props();
  const discount = (coupon) =>
    coupon.kind === "percent"
      ? `${coupon.amount}%`
      : formatPrice(coupon.amount);
</script>

<svelte:head><title>Coupons · Admin · Fieldnote Supply</title></svelte:head>
<nav
  aria-label="Breadcrumb"
  class="mb-4 text-sm"
>
  <a href="/admin">Admin</a>
  / Coupons
</nav>
<h1>Coupons</h1>
{#if data.saved}<p
    class="alert-success mt-4"
    role="status"
  >
    Coupon {data.saved} saved.
  </p>{/if}
<section class="panel mt-6">
  <h2>All coupons</h2>
  <div class="mt-3 overflow-x-auto">
    <table class="data-table">
      <thead>
        <tr>
          <th>Code</th>
          <th>Discount</th>
          <th>Valid</th>
          <th>Minimum</th>
          <th>Used</th>
          <th><span class="sr-only">Actions</span></th>
        </tr>
      </thead>
      <tbody>
        {#each data.coupons as coupon (coupon.id)}
          <tr>
            <td class="font-medium">
              {coupon.code}{#if coupon.members_only}<span
                  class="ml-2 rounded bg-primary/10 px-2 text-xs text-primary"
                >
                  Members
                </span>{/if}
            </td>
            <td>{discount(coupon)}</td>
            <td class="whitespace-nowrap">
              {formatDate(coupon.starts_at)} – {formatDate(coupon.ends_at)}
            </td>
            <td>{formatPrice(coupon.min_subtotal_cents)}</td>
            <td>
              {coupon.used}{coupon.usage_limit === null
                ? ""
                : ` / ${coupon.usage_limit}`}
            </td>
            <td>
              <a
                class="btn-ghost"
                href="/admin/coupons/{coupon.id}"
              >
                Edit
                <span class="sr-only">{coupon.code}</span>
              </a>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
</section>
<section class="panel mt-6 space-y-4">
  <h2>New coupon</h2>
  <FormAlert {form} />
  <CouponForm
    action="?/create"
    values={form?.values ?? { kind: "percent" }}
    fields={form?.fields ?? {}}
    submitLabel="Create coupon"
  />
</section>
