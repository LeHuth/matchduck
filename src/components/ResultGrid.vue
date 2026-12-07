<script setup lang="ts">
import type { QueryResult } from "../types";

defineProps<{ result: QueryResult }>();

/** Lists and structs arrive as JSON; everything else shows as it is. */
function display(value: unknown): string {
  if (value === null) return "";
  if (typeof value === "object") return JSON.stringify(value);
  return String(value);
}
</script>

<template>
  <div class="grid-wrap">
    <table class="grid">
      <thead>
        <tr>
          <th class="row-number">#</th>
          <th v-for="column in result.columns" :key="column">{{ column }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="(row, index) in result.rows" :key="index">
          <td class="row-number">{{ index + 1 }}</td>
          <td v-for="(value, column) in row" :key="column" :class="{ empty: value === null }">
            {{ value === null ? "NULL" : display(value) }}
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.grid-wrap {
  max-height: 60vh;
  overflow: auto;
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.grid {
  border-collapse: collapse;
  font-size: 12px;
  white-space: nowrap;
}

th,
td {
  max-width: 320px;
  padding: 4px 8px;
  border-bottom: 1px solid var(--border);
  border-right: 1px solid var(--border);
  overflow: hidden;
  text-overflow: ellipsis;
  text-align: left;
}

th {
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--band);
  color: var(--text-2);
  font-weight: 500;
}

.row-number {
  color: var(--text-3);
  font-variant-numeric: tabular-nums;
  text-align: right;
}

th.row-number {
  left: 0;
  z-index: 2;
}

.empty {
  color: var(--text-3);
  font-size: 11px;
}
</style>
