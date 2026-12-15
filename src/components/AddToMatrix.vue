<script setup lang="ts">
import { computed, reactive, watch } from "vue";
import { Grid3x3 } from "lucide-vue-next";
import SelectMenu from "./SelectMenu.vue";
import { addToMatrix, state } from "../store";
import type { CustomerSource, MatchSpec } from "../types";

const props = defineProps<{ match: MatchSpec }>();

const columnsOf = (table: string) => state.tables.find((candidate) => candidate.name === table)?.columns ?? [];
const columnOptions = (table: string) => columnsOf(table).map((column) => ({ value: column.name, label: column.name }));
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
      <SelectMenu v-model="source.sharcIdColumn" :options="columnOptions(sharcTable)" placeholder="Kino ID column" label="Kino ID column" />

      <span class="label">Customer</span>
      <span class="mono table" :title="customerTable">{{ customerTable }}</span>
      <SelectMenu
        v-model="source.customerIdColumn"
        :options="columnOptions(customerTable)"
        placeholder="Theater ID column"
        label="Theater ID column"
      />

      <span class="label">Name</span>
      <input v-model="source.customer" class="name" placeholder="e.g. Tobis" spellcheck="false" />
      <button class="pill" title="The other table holds the SHARC cinemas" @click="swapSides">Swap SHARC and customer</button>
    </div>
    <div class="actions">
      <span class="muted">
        A SHARC cinema may get several theaters; a theater that matches several SHARC cinemas is left out and listed on
        the Matrix page. Adding {{ source.customer || "a customer" }}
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
  gap: var(--space-xs) var(--space-sm);
}

.label {
  color: var(--ink-subtle);
  font-weight: 500;
}

.table {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.select {
  min-width: 0;
}

.name {
  height: var(--control-height);
  min-width: 0;
  padding: 0 var(--space-xs);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-md);
  background: var(--surface-1);
}

.name:focus {
  outline: none;
  border-color: var(--hairline-strong);
}

.actions {
  display: flex;
  align-items: center;
  gap: var(--space-sm);
  margin-top: var(--space-sm);
}

.actions .muted {
  flex: 1;
  font-size: var(--text-caption);
}
</style>
