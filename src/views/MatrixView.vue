<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { Trash2 } from "lucide-vue-next";
import ResultGrid from "../components/ResultGrid.vue";
import { api } from "../api";
import { errorMessage, refreshMatrix, removeFromMatrix, state } from "../store";
import type { QueryResult } from "../types";

const matrix = ref<QueryResult | null>(null);
const confirming = ref<string | null>(null);

function byCustomer<Entry extends { customer: string }>(entries: Entry[]) {
  const groups = new Map<string, Entry[]>();
  for (const entry of entries) {
    groups.set(entry.customer, [...(groups.get(entry.customer) ?? []), entry]);
  }
  return groups;
}
const unresolvedByCustomer = computed(() => byCustomer(state.matrix.unresolved));
const severalByCustomer = computed(() => byCustomer(state.matrix.severalTheaters));

/** The view exists once a customer has pairs; it shows at most the first 1,000 rows here. */
async function loadMatrix() {
  if (!state.matrix.customers.some((customer) => customer.pairs > 0)) {
    matrix.value = null;
    return;
  }
  try {
    matrix.value = await api.query("SELECT * FROM matching_matrix");
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

async function remove(customer: string) {
  confirming.value = null;
  await removeFromMatrix(customer);
}

onMounted(async () => {
  try {
    await refreshMatrix();
  } catch (error) {
    state.notice = errorMessage(error);
  }
});
watch(() => state.matrix, loadMatrix, { immediate: true });
</script>

<template>
  <div class="matrix">
    <header>
      <h1>Matching matrix</h1>
      <p class="muted">
        Which theater ID of each customer belongs to which SHARC Kino ID. Add a customer from a match on the Query page:
        match SHARC and the customer's table on the FFA number, then click <strong>Add to matrix</strong>. A customer
        that has a fill run is added with its filled numbers by <strong>Share</strong> &gt; <strong>Add to matrix</strong> on the Fill page. In SQL and
        Beekeeper, the matrix is the view <code>matching_matrix</code>; the pairs are in <code>matchduck_matches</code>.
      </p>
    </header>

    <section class="card">
      <div class="card-header">
        <span class="card-title">Customers</span>
      </div>
      <p v-if="!state.matrix.customers.length" class="muted">No customers yet.</p>
      <table v-else class="list">
        <thead>
          <tr>
            <th>Customer</th>
            <th class="number">Pairs</th>
            <th class="number" title="SHARC cinemas paired with more than one theater of the customer">Several theaters</th>
            <th class="number">Ambiguous</th>
            <th>Matched by</th>
            <th>Added (UTC)</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <tr v-for="customer in state.matrix.customers" :key="customer.customer">
            <td class="strong">{{ customer.customer }}</td>
            <td class="number">{{ customer.pairs.toLocaleString() }}</td>
            <td class="number" :class="{ warn: customer.severalTheaters }">{{ customer.severalTheaters.toLocaleString() }}</td>
            <td class="number" :class="{ warn: customer.unresolved }">{{ customer.unresolved.toLocaleString() }}</td>
            <td class="mono muted">{{ customer.matchedBy }}</td>
            <td class="muted">{{ customer.matchedAt }}</td>
            <td class="actions">
              <template v-if="confirming === customer.customer">
                <button class="pill danger" @click="remove(customer.customer)">Remove</button>
                <button class="pill" @click="confirming = null">Cancel</button>
              </template>
              <button v-else class="icon-button" title="Remove from the matrix" @click="confirming = customer.customer">
                <Trash2 :size="13" />
              </button>
            </td>
          </tr>
        </tbody>
      </table>
    </section>

    <section v-if="state.matrix.severalTheaters.length" class="card">
      <div class="card-header">
        <span class="card-title">SHARC cinemas with several theaters</span>
        <span class="muted">in the matrix with all of them; often an old and a new record of one cinema</span>
      </div>
      <div v-for="[customer, pairings] in severalByCustomer" :key="customer" class="group">
        <h2>{{ customer }}</h2>
        <table class="list">
          <thead>
            <tr>
              <th>SHARC Kino ID</th>
              <th>{{ customer }} theater IDs</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="pairing in pairings" :key="pairing.sharcKinoId">
              <td class="mono">{{ pairing.sharcKinoId }}</td>
              <td class="mono">{{ pairing.customerTheaterIds }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>

    <section v-if="state.matrix.unresolved.length" class="card">
      <div class="card-header">
        <span class="card-title">Ambiguous, left out</span>
        <span class="muted">resolve them in the data and add the customer again</span>
      </div>
      <div v-for="[customer, openPairs] in unresolvedByCustomer" :key="customer" class="group">
        <h2>{{ customer }}</h2>
        <table class="list">
          <thead>
            <tr>
              <th>SHARC Kino ID</th>
              <th>{{ customer }} theater ID</th>
              <th>Why</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="open in openPairs" :key="`${open.sharcKinoId}|${open.customerTheaterId}`">
              <td class="mono">{{ open.sharcKinoId }}</td>
              <td class="mono">{{ open.customerTheaterId }}</td>
              <td class="muted">{{ open.reason }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </section>

    <section v-if="matrix" class="card">
      <div class="card-header">
        <span class="card-title">Matrix</span>
        <span class="muted">{{ matrix.rows.length.toLocaleString() }}{{ matrix.truncated ? "+" : "" }} SHARC cinemas</span>
      </div>
      <ResultGrid :result="matrix" />
    </section>
  </div>
</template>

<style scoped>
.matrix {
  display: grid;
  gap: var(--space-sm);
  min-width: 0;
}

h1 {
  margin: 0 0 var(--space-xxs);
  font-size: var(--text-card-title);
  letter-spacing: -0.4px;
  font-weight: 500;
}

h2 {
  margin: var(--space-xs) 0 var(--space-xxs);
  font-size: var(--text-body-sm);
  font-weight: 500;
}

p {
  margin: 0;
}

.list {
  width: 100%;
  border-collapse: collapse;
}

.list th,
.list td {
  padding: var(--space-xxs) var(--space-xs);
  border-bottom: 1px solid var(--hairline);
  text-align: left;
}

.list th {
  color: var(--ink-subtle);
  font-size: var(--text-caption);
  font-weight: 500;
}

.list tbody tr:last-child td {
  border-bottom: 0;
}

.number {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.list th.number {
  text-align: right;
}

.strong {
  font-weight: 500;
}

.warn {
  color: var(--warn);
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-xs);
}

.group + .group {
  margin-top: var(--space-xs);
}
</style>
