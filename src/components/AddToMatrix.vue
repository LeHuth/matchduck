<script setup lang="ts">
import { computed, reactive, watch } from "vue";
import { Grid3x3 } from "lucide-vue-next";
import { addToMatrix, state } from "../store";
import type { CustomerSource, MatchSpec } from "../types";

const props = defineProps<{ match: MatchSpec }>();

const columnsOf = (table: string) => state.tables.find((candidate) => candidate.name === table)?.columns ?? [];
const sourcePrefix = (table: string) => table.split("_")[0] ?? table;
/** The first column whose name fits, so the usual exports need no picking. */
const guessColumn = (table: string, pattern: RegExp) =>
  columnsOf(table).find((column) => pattern.test(column.name) && !/ffa/i.test(column.name))?.name ?? "";

const source = reactive<CustomerSource>(defaults(props.match));

function defaults(match: MatchSpec): CustomerSource {
  const sharcSide = /^sharc/i.test(match.left) && !/^sharc/i.test(match.right) ? "left" : "right";
  const sharcTable = sharcSide === "left" ? match.left : match.right;
  const customerTable = sharcSide === "left" ? match.right : match.left;
  return {
    customer: sourcePrefix(customerTable),
    left: match.left,
    leftKey: match.leftColumn,
    right: match.right,
    rightKey: match.rightColumn,
    ignoreZero: match.ignoreZero,
    sharcSide,
    sharcIdColumn: guessColumn(sharcTable, /kino.?id/i),
    customerIdColumn: guessColumn(customerTable, /theater.?id/i),
  };
}

// A new match starts over with its own guesses.
watch(
  () => props.match,
  (match) => Object.assign(source, defaults(match)),
);

const sharcTable = computed(() => (source.sharcSide === "left" ? source.left : source.right));
const customerTable = computed(() => (source.sharcSide === "left" ? source.right : source.left));
const complete = computed(() => Boolean(source.customer.trim() && source.sharcIdColumn && source.customerIdColumn));

function swapSides() {
  source.sharcSide = source.sharcSide === "left" ? "right" : "left";
  source.sharcIdColumn = guessColumn(sharcTable.value, /kino.?id/i);
  source.customerIdColumn = guessColumn(customerTable.value, /theater.?id/i);
  source.customer = sourcePrefix(customerTable.value);
}
</script>

<template>
  <section class="card">
    <div class="card-header">
      <span class="card-title">Add to the matching matrix</span>
      <span class="muted">pairs SHARC Kino IDs with the customer's theater IDs where {{ match.leftColumn }} = {{ match.rightColumn }}</span>
    </div>
    <div class="fields">
      <span class="label">SHARC</span>
      <span class="mono table" :title="sharcTable">{{ sharcTable }}</span>
      <select v-model="source.sharcIdColumn">
        <option value="" disabled>Kino ID column</option>
        <option v-for="column in columnsOf(sharcTable)" :key="column.name">{{ column.name }}</option>
      </select>

      <span class="label">Customer</span>
      <span class="mono table" :title="customerTable">{{ customerTable }}</span>
      <select v-model="source.customerIdColumn">
        <option value="" disabled>Theater ID column</option>
        <option v-for="column in columnsOf(customerTable)" :key="column.name">{{ column.name }}</option>
      </select>

      <span class="label">Name</span>
      <input v-model="source.customer" class="name" placeholder="e.g. Tobis" spellcheck="false" />
      <button class="pill" title="The other table holds the SHARC cinemas" @click="swapSides">Swap SHARC and customer</button>
    </div>
    <div class="actions">
      <span class="muted">
        Only clear 1:1 pairs go in; ambiguous ones are listed on the Matrix page. Adding {{ source.customer || "a customer" }}
        again replaces its pairs.
      </span>
      <button class="pill active" :disabled="!complete || state.addingToMatrix" @click="addToMatrix({ ...source })">
        <Grid3x3 :size="13" /> Add to matrix
      </button>
    </div>
  </section>
</template>

<style scoped>
.fields {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) minmax(0, 1fr);
  align-items: center;
  gap: 8px 10px;
}

.label {
  color: var(--text-2);
  font-weight: 500;
}

.table {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

select,
.name {
  height: 28px;
  min-width: 0;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
}

.name:focus {
  outline: none;
  border-color: var(--focus);
}

.actions {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-top: 12px;
}

.actions .muted {
  flex: 1;
  font-size: 12px;
}
</style>
