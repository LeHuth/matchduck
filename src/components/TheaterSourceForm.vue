<script lang="ts">
import type { TheaterSource } from "../types";

/** True when every required table and column is chosen. */
export function theaterSourceComplete(source: TheaterSource | null): boolean {
  if (!source) return false;
  if (source.kind === "vs") return Boolean(source.theater && source.address && source.city);
  return Boolean(source.table && source.columns.id && source.columns.name && source.columns.ffa);
}
</script>

<script setup lang="ts">
import { computed, ref } from "vue";
import { api } from "../api";
import { errorMessage, state } from "../store";
import type { FlatColumns } from "../types";

/** One list of cinemas: pick a table, and the form fills in what matchduck suggests for it. */
const source = defineModel<TheaterSource | null>({ required: true });

const error = ref<string | null>(null);
const suggesting = ref(false);
let suggestRequest = 0;

const columnsOf = (table: string) =>
  state.tables.find((candidate) => candidate.name === table)?.columns.map((column) => column.name) ?? [];
/** Keeps a chosen table or column that no longer exists selectable, so editing shows what's stored. */
const withCurrent = (names: string[], current: string | null) => (current && !names.includes(current) ? [...names, current] : names);
const tableNames = computed(() => state.tables.map((table) => table.name));
const mainTable = (value: TheaterSource | null) => (value ? (value.kind === "flat" ? value.table : value.theater) : "");

const flatFields: { field: keyof FlatColumns; label: string; optional: boolean }[] = [
  { field: "id", label: "ID", optional: false },
  { field: "name", label: "Name", optional: false },
  { field: "ffa", label: "FFA number", optional: false },
  { field: "street", label: "Street", optional: true },
  { field: "postalCode", label: "Postal code", optional: true },
  { field: "city", label: "Town", optional: true },
];

async function pickTable(table: string) {
  const request = ++suggestRequest;
  suggesting.value = true;
  error.value = null;
  try {
    const suggested = await api.suggestTheaterSource(table);
    if (request === suggestRequest) source.value = suggested;
  } catch (failure) {
    if (request === suggestRequest) error.value = errorMessage(failure);
  } finally {
    if (request === suggestRequest) suggesting.value = false;
  }
}

function setColumn(field: keyof FlatColumns, column: string | null) {
  if (source.value?.kind === "flat") source.value = { ...source.value, columns: { ...source.value.columns, [field]: column } };
}

function setVsTable(field: "address" | "city", table: string) {
  if (source.value?.kind === "vs") source.value = { ...source.value, [field]: table };
}
</script>

<template>
  <div class="theater-source">
    <label class="row">
      <span class="label">Table</span>
      <select :value="mainTable(source)" :disabled="suggesting" @change="pickTable(($event.target as HTMLSelectElement).value)">
        <option value="" disabled>Choose a table</option>
        <option v-for="table in withCurrent(tableNames, mainTable(source))" :key="table" :value="table">{{ table }}</option>
      </select>
    </label>
    <p v-if="error" class="error">{{ error }}</p>

    <template v-if="source?.kind === 'vs'">
      <p class="hint">A VS dump: the address comes from <code>Adresse</code>, the town from <code>Ort</code>.</p>
      <label class="row">
        <span class="label">Adresse</span>
        <select :value="source.address" @change="setVsTable('address', ($event.target as HTMLSelectElement).value)">
          <option value="" disabled>Choose a table</option>
          <option v-for="table in withCurrent(tableNames, source.address)" :key="table" :value="table">{{ table }}</option>
        </select>
      </label>
      <label class="row">
        <span class="label">Ort</span>
        <select :value="source.city" @change="setVsTable('city', ($event.target as HTMLSelectElement).value)">
          <option value="" disabled>Choose a table</option>
          <option v-for="table in withCurrent(tableNames, source.city)" :key="table" :value="table">{{ table }}</option>
        </select>
      </label>
    </template>

    <template v-else-if="source?.kind === 'flat'">
      <label v-for="{ field, label, optional } in flatFields" :key="field" class="row">
        <span class="label">{{ label }}</span>
        <select
          :value="source.columns[field]"
          :class="{ missing: !optional && !source.columns[field] }"
          @change="setColumn(field, ($event.target as HTMLSelectElement).value || null)"
        >
          <option v-if="optional" value="">none</option>
          <option v-else value="" disabled>Choose a column</option>
          <option v-for="column in withCurrent(columnsOf(source.table), source.columns[field])" :key="column" :value="column">
            {{ column }}
          </option>
        </select>
      </label>
    </template>
  </div>
</template>

<style scoped>
.theater-source {
  display: grid;
  gap: 6px;
}

.row {
  display: grid;
  grid-template-columns: 100px minmax(0, 1fr);
  align-items: center;
  gap: 10px;
}

.label {
  color: var(--text-2);
  font-weight: 500;
}

select {
  height: 28px;
  min-width: 0;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
}

select.missing {
  border-color: var(--warn);
}

.hint {
  margin: 0;
  color: var(--text-3);
  font-size: 12px;
}

.error {
  margin: 0;
  color: var(--bad);
  font-size: 12px;
  overflow-wrap: anywhere;
}
</style>
