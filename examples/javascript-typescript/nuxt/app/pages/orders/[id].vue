<script setup lang="ts">
import { validateReturn } from "#shared/validation";

definePageMeta({ middleware: "auth" });
const route = useRoute();
const { formatPrice } = usePrice();
const { user, isStaff } = useSession();
const { data, error, refresh } = await useFetch(
  `/api/orders/${route.params.id}`,
);
if (error.value)
  throw createError({
    status: error.value.status ?? 404,
    statusText: error.value.statusText ?? "Error",
    message: errorMessage(error.value),
    fatal: true,
  });
const quantities = reactive<Record<number, number | string>>({});
const f = useFormErrors();
const reason = ref("");
const message = ref<{ kind: string; text: string } | null>(
  route.query.placed
    ? {
        kind: "success",
        text: "Thank you, your order is placed. A confirmation email is on its way.",
      }
    : null,
);
const canReturn = computed(
  () =>
    data.value?.status === "delivered" &&
    data.value.user_id === user.value?.id &&
    new Date().toISOString() <= (data.value.return_open_until ?? ""),
);

async function run(action: () => Promise<unknown>, success: string) {
  try {
    await action();
    message.value = { kind: "success", text: success };
    await refresh();
  } catch (problem) {
    message.value = { kind: "danger", text: errorMessage(problem) };
  }
}
async function submitReturn() {
  const items = Object.entries(quantities).map(([lineId, quantity]) => ({
    lineId: Number(lineId),
    quantity,
  }));
  message.value = null;
  if (
    !f.check(
      validateReturn({ items, reason: reason.value }, data.value?.lines ?? []),
    )
  )
    return;
  try {
    await $fetch(`/api/orders/${route.params.id}/returns`, {
      method: "POST",
      body: { items, reason: reason.value },
    });
    message.value = {
      kind: "success",
      text: "Return requested; a manager will review it.",
    };
    for (const key of Object.keys(quantities)) delete quantities[Number(key)];
    reason.value = "";
    await refresh();
  } catch (problem) {
    f.fail(problem);
  }
}
</script>

<template>
  <div v-if="data">
    <h1>Order #{{ data.id }}</h1>
    <div
      v-if="message"
      :class="`alert alert-${message.kind}`"
      :role="message.kind === 'danger' ? 'alert' : 'status'"
    >
      {{ message.text }}
    </div>
    <div
      v-if="f.summary.value"
      class="alert alert-danger"
      role="alert"
    >
      {{ f.summary.value }}
    </div>
    <p>
      <span class="badge text-bg-primary">
        {{ data.status.replace("_", " ") }}
      </span>
      <span
        v-if="data.tracking_number"
        class="ms-2"
      >
        Tracking {{ data.tracking_number }}
      </span>
    </p>
    <p class="small text-body-secondary">
      Placed {{ data.created_at.slice(0, 10) }} · ships to {{ data.address }}
      <template v-if="isStaff">· {{ data.email }}</template>
    </p>
    <div class="row g-4">
      <div class="col-12 col-lg-8">
        <form
          novalidate
          @submit.prevent="submitReturn"
        >
          <div class="table-responsive">
            <table class="table align-middle">
              <thead>
                <tr>
                  <th scope="col">Item</th>
                  <th scope="col">Qty</th>
                  <th scope="col">Paid</th>
                  <th scope="col">Returned</th>
                  <th
                    v-if="canReturn"
                    scope="col"
                  >
                    Return qty
                  </th>
                </tr>
              </thead>
              <tbody>
                <tr
                  v-for="line in data.lines"
                  :key="line.id"
                >
                  <td>{{ line.name }}</td>
                  <td>{{ line.quantity }}</td>
                  <td>{{ formatPrice(line.paid_cents) }}</td>
                  <td>{{ line.returned }}</td>
                  <td v-if="canReturn">
                    <input
                      v-model="quantities[line.id]"
                      v-bind="f.field(`line-${line.id}`)"
                      class="form-control"
                      style="width: 6rem"
                      type="number"
                      inputmode="numeric"
                      min="0"
                      :max="line.quantity - line.returned"
                      :aria-label="`Return quantity for ${line.name}`"
                    />
                    <FieldError
                      :id="`line-${line.id}`"
                      :message="f.errors[`line-${line.id}`]"
                    />
                  </td>
                </tr>
              </tbody>
            </table>
          </div>
          <template v-if="canReturn">
            <p class="small">
              Policy v{{ data.policy.version }}: {{ data.policy.summary }} Open
              until {{ data.return_open_until?.slice(0, 10) }}.
            </p>
            <label
              class="form-label"
              for="reason"
            >
              Reason
            </label>
            <textarea
              v-model="reason"
              v-bind="f.field('reason')"
              class="form-control"
              rows="2"
            />
            <FieldError
              id="reason"
              :message="f.errors.reason"
            />
            <p
              v-if="f.errors.items"
              id="items"
              class="text-danger small mb-0"
              tabindex="-1"
            >
              {{ f.errors.items }}
            </p>
            <button
              class="btn btn-outline-primary mt-2"
              type="submit"
            >
              Request return
            </button>
          </template>
        </form>
        <button
          v-if="
            ['pending', 'packed'].includes(data.status) &&
            data.user_id === user?.id
          "
          class="btn btn-outline-danger mt-3"
          type="button"
          @click="
            run(
              () =>
                $fetch(`/api/orders/${data!.id}/cancel`, { method: 'POST' }),
              'Order cancelled and refunded',
            )
          "
        >
          Cancel order
        </button>
        <h2 class="h5 mt-4">Returns</h2>
        <p
          v-if="!data.returns.length"
          class="text-body-secondary"
        >
          No returns.
        </p>
        <ul class="list-group">
          <li
            v-for="item in data.returns"
            :key="item.id"
            class="list-group-item"
          >
            {{ item.quantity }} ×
            {{ data.lines.find((line) => line.id === item.line_id)?.name }} ·
            {{ item.status }} · refund {{ formatPrice(item.refund_cents) }}
          </li>
        </ul>
      </div>
      <aside class="col-12 col-lg-4">
        <div class="card card-body mb-3">
          <OrderTotals :quote="data" />
          <p
            v-if="data.refunded_cents"
            class="mb-0"
          >
            Refunded {{ formatPrice(data.refunded_cents) }}
          </p>
        </div>
        <h2 class="h5">Tracking</h2>
        <ol class="list-group list-group-numbered">
          <li
            v-for="event in data.events"
            :key="event.created_at + event.status"
            class="list-group-item small"
          >
            {{ event.created_at.slice(0, 16).replace("T", " ") }} ·
            {{ event.note }}
          </li>
        </ol>
      </aside>
    </div>
  </div>
</template>
