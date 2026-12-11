<script setup lang="ts">
import type { DetailRecordPart, DetailSourceRows } from "../types";

/** The rows of a source table with one ID: each table of a row as columns and values. */
defineProps<{ rows: DetailSourceRows }>();

const deciding = ["betreiber", "geschlossen", "notiz", "klassifizierung", "status", "spielzeit", "inhaber"];
const decides = (column: string) => deciding.some((word) => column.toLowerCase().includes(word));

/** The columns that most often decide a case first, the rest in table order. */
const ordered = (part: DetailRecordPart) => [
  ...part.fields.filter((field) => decides(field.column)),
  ...part.fields.filter((field) => !decides(field.column)),
];

function shown(value: unknown): string {
  if (typeof value === "string") return value;
  if (typeof value === "number" || typeof value === "boolean") return String(value);
  return JSON.stringify(value);
}
</script>

<template>
  <p v-if="rows.problem" class="warn">{{ rows.problem }}</p>
  <p v-else-if="!rows.rows.length" class="muted">No row has this ID any more.</p>
  <template v-else>
    <p v-if="rows.total > rows.rows.length" class="muted note">
      {{ rows.total.toLocaleString() }} rows have this ID; the first {{ rows.rows.length }} are shown.
    </p>
    <p v-else-if="rows.total > 1" class="muted note">{{ rows.total }} rows have this ID.</p>
    <div v-for="(row, index) in rows.rows" :key="index" class="source-row">
      <table v-for="(part, partIndex) in row" :key="partIndex" class="fields">
        <caption class="mono muted">
          {{ part.table }}<template v-if="rows.rows.length > 1">, row {{ index + 1 }}</template>
        </caption>
        <tbody>
          <tr v-for="field in ordered(part)" :key="field.column" :class="{ deciding: decides(field.column) }">
            <th>{{ field.column }}</th>
            <td>{{ shown(field.value) }}</td>
          </tr>
          <tr v-if="!part.fields.length">
            <td colspan="2" class="muted">No values.</td>
          </tr>
        </tbody>
      </table>
    </div>
  </template>
</template>

<style scoped>
p {
  margin: 0 0 var(--space-xs);
  overflow-wrap: anywhere;
}

.note {
  font-size: var(--text-caption);
}

.warn {
  color: var(--warn);
}

.source-row + .source-row {
  margin-top: var(--space-sm);
}

.fields {
  width: 100%;
  border-collapse: collapse;
  table-layout: fixed;
}

.fields + .fields {
  margin-top: var(--space-xs);
}

caption {
  padding: 0 0 var(--space-xxs);
  text-align: left;
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

.fields th,
.fields td {
  padding: var(--space-xxs) var(--space-xs);
  border-top: 1px solid var(--hairline);
  text-align: left;
  vertical-align: top;
  overflow-wrap: anywhere;
}

.fields th {
  width: 36%;
  color: var(--ink-subtle);
  font-weight: 400;
}

.fields td {
  white-space: pre-wrap;
}

.fields tr.deciding th {
  color: var(--ink);
  font-weight: 500;
}

.fields tr.deciding td {
  background: var(--surface-2);
}
</style>
