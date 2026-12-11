<script setup lang="ts">
import { computed, ref } from "vue";
import { Trash2 } from "lucide-vue-next";
import { deleteTable, showTable, state } from "../store";
import type { TableInfo } from "../types";

const props = defineProps<{ table: TableInfo }>();

const confirmingDelete = ref(false);

/** Each column with the relation it starts, if any; DuckDB's names ignore case. */
const rows = computed(() =>
  props.table.columns.map((column) => ({
    column,
    relation: state.relations.relations.find(
      (relation) =>
        relation.table.toLowerCase() === props.table.name.toLowerCase() &&
        relation.column.toLowerCase() === column.name.toLowerCase(),
    ),
  })),
);
</script>

<template>
  <div class="table-view">
    <header>
      <h1>{{ table.name }}</h1>
      <span class="muted">{{ table.rows.toLocaleString() }} rows · {{ table.columns.length }} columns</span>
      <span class="spacer" />
      <button v-if="!confirmingDelete" class="pill" @click="confirmingDelete = true">
        <Trash2 :size="13" /> Delete table
      </button>
    </header>
    <div v-if="confirmingDelete" class="confirm">
      <span>
        Delete {{ table.name }} from the database? The CSV file stays on disk, and the table's relations come back
        when you import it again.
      </span>
      <button class="pill danger" @click="deleteTable(table.name)">Delete</button>
      <button class="pill" @click="confirmingDelete = false">Cancel</button>
    </div>
    <section class="card">
      <div class="card-header">
        <span class="card-title">Columns</span>
      </div>
      <table>
        <thead>
          <tr>
            <th class="position">#</th>
            <th>Name</th>
            <th>Type</th>
            <th>Points to</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="({ column, relation }, index) in rows" :key="column.name">
            <td class="position">{{ index + 1 }}</td>
            <td>{{ column.name }}</td>
            <td class="mono muted">{{ column.dataType }}</td>
            <td>
              <template v-if="relation">
                <button class="link" @click="showTable(relation.refTable)">
                  {{ relation.refTable }}.{{ relation.refColumn }}
                </button>
                <span v-if="!relation.hasKey" class="no-key" title="Not a foreign key in the database; see Relations">
                  no key
                </span>
              </template>
            </td>
          </tr>
        </tbody>
      </table>
    </section>
  </div>
</template>

<style scoped>
.table-view {
  display: grid;
  gap: var(--space-sm);
  max-width: 760px;
}

header {
  display: flex;
  align-items: baseline;
  gap: var(--space-sm);
}

.spacer {
  flex: 1;
}

.confirm {
  display: flex;
  align-items: center;
  gap: var(--space-xs);
  padding: var(--space-xs) var(--space-sm);
  border: 1px solid var(--bad-border);
  border-radius: var(--radius-md);
  background: var(--bad-band);
}

.confirm span {
  flex: 1;
}

h1 {
  margin: 0;
  font-size: var(--text-card-title);
  letter-spacing: -0.4px;
  font-weight: 500;
}

table {
  width: 100%;
  border-collapse: collapse;
}

th,
td {
  padding: var(--space-xxs) var(--space-xs);
  border-bottom: 1px solid var(--hairline);
  text-align: left;
}

th {
  color: var(--ink-subtle);
  font-size: var(--text-caption);
  font-weight: 500;
}

tbody tr:last-child td {
  border-bottom: 0;
}

.link {
  padding: 0;
  border: 0;
  background: none;
  font-family: var(--mono);
  font-size: var(--text-caption);
  text-decoration: underline;
  text-decoration-color: var(--ink-tertiary);
  text-underline-offset: 2px;
}

.no-key {
  margin-left: var(--space-xs);
  color: var(--warn);
  font-size: var(--text-caption);
}

.position {
  width: 40px;
  color: var(--ink-tertiary);
  font-variant-numeric: tabular-nums;
}
</style>
