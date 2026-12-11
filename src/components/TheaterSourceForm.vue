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
import { ref } from "vue";
import { api } from "../api";
import SelectMenu from "./SelectMenu.vue";
import { tableSelectGroups } from "../tableGroups";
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
/** An optional column starts with "none" (value ""), which clears it. */
const columnOptions = (table: string, current: string | null, optional: boolean) => [
  ...(optional ? [{ value: "", label: "none" }] : []),
  ...withCurrent(columnsOf(table), current).map((column) => ({ value: column, label: column })),
];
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
      <SelectMenu
        :model-value="mainTable(source)"
        :groups="tableSelectGroups(state.tables, mainTable(source))"
        :disabled="suggesting"
        placeholder="Choose a table"
        @update:model-value="pickTable"
      />
    </label>
    <p v-if="error" class="error">{{ error }}</p>

    <template v-if="source?.kind === 'vs'">
      <p class="hint">A VS dump: the address comes from <code>Adresse</code>, the town from <code>Ort</code>.</p>
      <label class="row">
        <span class="label">Adresse</span>
        <SelectMenu
          :model-value="source.address"
          :groups="tableSelectGroups(state.tables, source.address)"
          placeholder="Choose a table"
          @update:model-value="(table) => setVsTable('address', table)"
        />
      </label>
      <label class="row">
        <span class="label">Ort</span>
        <SelectMenu
          :model-value="source.city"
          :groups="tableSelectGroups(state.tables, source.city)"
          placeholder="Choose a table"
          @update:model-value="(table) => setVsTable('city', table)"
        />
      </label>
    </template>

    <template v-else-if="source?.kind === 'flat'">
      <label v-for="{ field, label, optional } in flatFields" :key="field" class="row">
        <span class="label">{{ label }}</span>
        <SelectMenu
          :model-value="source.columns[field] ?? (optional ? '' : null)"
          :options="columnOptions(source.table, source.columns[field], optional)"
          :invalid="!optional && !source.columns[field]"
          placeholder="Choose a column"
          @update:model-value="(column) => setColumn(field, column || null)"
        />
      </label>
    </template>
  </div>
</template>

<style scoped>
.theater-source {
  display: grid;
  gap: var(--space-xs);
}

.row {
  display: grid;
  grid-template-columns: 100px minmax(0, 1fr);
  align-items: center;
  gap: var(--space-sm);
}

.label {
  color: var(--ink-subtle);
  font-weight: 500;
}


.hint {
  margin: 0;
  color: var(--ink-tertiary);
  font-size: var(--text-caption);
}

.error {
  margin: 0;
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
