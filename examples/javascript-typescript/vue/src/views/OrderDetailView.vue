<script setup>
import { reactive, ref } from "vue";
import { formatMoney } from "../../shared/money.js";
import { validateReturn } from "../../shared/validation.js";
import { api, rejectIfInvalid } from "../api/client.js";
import FormField from "../components/FormField.vue";
import StatusMessage from "../components/StatusMessage.vue";
import { useAction, useResource } from "../composables/useResource.js";
import { useSessionStore } from "../stores/session.js";

const props = defineProps({ id: { type: String, required: true } });
const session = useSessionStore();
const {
  data: order,
  error,
  loading,
} = useResource(
  () => api(`/orders/${props.id}`),
  () => props.id,
);
const returnLines = reactive({});
const reason = ref("");

const NEXT = {
  pending: "packed",
  packed: "in_transit",
  in_transit: "delivered",
};
const cancel = useAction(async () => {
  order.value = await api(`/orders/${props.id}/cancel`, {
    method: "POST",
    body: {},
  });
  return "Order cancelled and refunded.";
});
const advance = useAction(async (status) => {
  order.value = await api(`/orders/${props.id}/shipment`, {
    method: "POST",
    body: { status },
  });
  return `Shipment marked ${status.replace("_", " ")}.`;
});
const requestReturn = useAction(async () => {
  rejectIfInvalid(
    validateReturn(
      { reason: reason.value, quantities: returnLines },
      order.value.items,
    ),
  );
  const lines = Object.entries(returnLines)
    .filter(([, quantity]) => quantity !== "")
    .map(([itemId, quantity]) => ({ itemId: Number(itemId), quantity }));
  order.value = await api(`/orders/${props.id}/returns`, {
    method: "POST",
    body: { lines, reason: reason.value },
  });
  reason.value = "";
  Object.keys(returnLines).forEach((key) => delete returnLines[key]);
  return "Return requested. We will email you once it is reviewed.";
});
</script>

<template>
  <StatusMessage
    :loading="loading && !order"
    :error="error"
  />
  <article
    v-if="order"
    class="stack"
  >
    <h1>Order {{ order.number }}</h1>
    <p>
      Status:
      <span class="badge rounded-pill text-bg-secondary">
        {{ order.status }}
      </span>
      · Shipment:
      <span class="badge rounded-pill text-bg-secondary">
        {{ order.shipment.status.replace("_", " ") }}
      </span>
      <span v-if="order.shipment.tracking_number">
        · Tracking {{ order.shipment.tracking_number }}
      </span>
    </p>
    <p class="text-body-secondary">
      Ship to {{ order.shipping_address }} · Payment
      {{ order.payment_reference }}
    </p>
    <div class="table-responsive">
      <table class="table align-middle">
        <thead>
          <tr>
            <th scope="col">Item</th>
            <th scope="col">Price</th>
            <th scope="col">Qty</th>
            <th scope="col">Returned</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="item in order.items"
            :key="item.id"
          >
            <td>{{ item.name }}</td>
            <td>{{ formatMoney(item.unit_price_cents) }}</td>
            <td>{{ item.quantity }}</td>
            <td>{{ item.returned_quantity }}</td>
          </tr>
        </tbody>
      </table>
    </div>
    <dl class="totals">
      <dt>Subtotal</dt>
      <dd>{{ formatMoney(order.subtotal_cents) }}</dd>
      <dt>Discounts</dt>
      <dd>
        −{{ formatMoney(order.discount_cents) }}
        <span v-if="order.coupon_code">({{ order.coupon_code }})</span>
      </dd>
      <dt>Shipping</dt>
      <dd>{{ formatMoney(order.shipping_cents) }}</dd>
      <dt>Total paid</dt>
      <dd>{{ formatMoney(order.total_cents) }}</dd>
      <dt>Refunded</dt>
      <dd>{{ formatMoney(order.refunded_cents) }}</dd>
    </dl>
    <p
      v-for="(action, index) in [cancel, advance]"
      :key="index"
    >
      <span
        v-if="action.message.value"
        class="status ok"
        role="status"
      >
        {{ action.message.value }}
      </span>
      <span
        v-if="action.error.value"
        class="status text-danger"
        role="alert"
      >
        {{ action.error.value }}
      </span>
    </p>
    <div class="actions">
      <button
        v-if="
          order.status === 'placed' &&
          ['pending', 'packed'].includes(order.shipment.status)
        "
        type="button"
        @click="cancel.run()"
        class="btn btn-primary"
      >
        Cancel order
      </button>
      <button
        v-if="session.isStaff && NEXT[order.shipment.status]"
        type="button"
        @click="advance.run(NEXT[order.shipment.status])"
        class="btn btn-primary"
      >
        Mark {{ NEXT[order.shipment.status].replace("_", " ") }}
      </button>
    </div>
    <section>
      <h2>Tracking</h2>
      <ol>
        <li
          v-for="event in order.events"
          :key="event.created_at + event.status"
        >
          {{ event.status.replace("_", " ") }} — {{ event.note }}
        </li>
      </ol>
    </section>
    <section v-if="order.returns.length">
      <h2>Returns</h2>
      <ul>
        <li
          v-for="item in order.returns"
          :key="item.id"
        >
          #{{ item.id }} {{ item.status }} — refund
          {{ formatMoney(item.refund_cents) }} — {{ item.reason }}
        </li>
      </ul>
    </section>
    <form
      v-if="
        order.user_id === session.user?.id &&
        order.shipment.status === 'delivered'
      "
      class="stack narrow"
      novalidate
      @submit.prevent="requestReturn.run()"
    >
      <h2>Return items</h2>
      <p class="text-body-secondary">
        Policy v{{ order.policy.version }}: {{ order.policy.summary }}
      </p>
      <FormField
        v-for="item in order.items"
        :id="`return-item-${item.id}`"
        :key="item.id"
        v-model="returnLines[item.id]"
        :label="`${item.name} (up to ${item.quantity - item.returned_quantity})`"
        type="number"
        inputmode="numeric"
        min="0"
        :max="item.quantity - item.returned_quantity"
        :error="requestReturn.fieldErrors.value[`item-${item.id}`]"
        @edit="requestReturn.clearField(`item-${item.id}`)"
      />
      <div>
        <label
          class="form-label"
          for="return-reason"
        >
          Reason
        </label>
        <textarea
          id="return-reason"
          v-model="reason"
          class="form-control"
          :class="{ 'is-invalid': requestReturn.fieldErrors.value.reason }"
          :aria-invalid="
            requestReturn.fieldErrors.value.reason ? 'true' : 'false'
          "
          :aria-describedby="
            requestReturn.fieldErrors.value.reason
              ? 'return-reason-error'
              : undefined
          "
          @input="requestReturn.clearField('reason')"
        />
        <div
          v-if="requestReturn.fieldErrors.value.reason"
          id="return-reason-error"
          class="invalid-feedback d-block"
        >
          {{ requestReturn.fieldErrors.value.reason }}
        </div>
      </div>
      <p
        v-if="requestReturn.error.value"
        class="alert alert-danger"
        role="alert"
      >
        {{ requestReturn.error.value }}
      </p>
      <p
        v-if="requestReturn.message.value"
        class="status ok"
        role="status"
      >
        {{ requestReturn.message.value }}
      </p>
      <button
        type="submit"
        :disabled="requestReturn.busy.value"
        class="btn btn-primary"
      >
        Request return
      </button>
    </form>
  </article>
</template>
