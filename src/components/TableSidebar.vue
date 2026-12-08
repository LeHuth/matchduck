<script setup lang="ts">
import { BookMarked, GitFork, Grid3x3, ListChecks, LoaderCircle, Plus, SquareTerminal, Table2 } from "lucide-vue-next";
import { startImport, showTable, state } from "../store";
import { pickDataFiles } from "../pickFiles";

async function pickAndImport() {
  await startImport(await pickDataFiles());
}
</script>

<template>
  <aside class="sidebar">
    <div class="workspace">
      <span class="workspace-name">matchduck</span>
      <span class="workspace-sub">CSV and Excel files as SQL tables</span>
    </div>

    <nav class="group">
      <button class="nav-item" :class="{ active: state.page === 'query' }" @click="state.page = 'query'">
        <SquareTerminal :size="15" :stroke-width="1.8" />
        <span class="table-name">Query</span>
      </button>
      <button class="nav-item" :class="{ active: state.page === 'reference' }" @click="state.page = 'reference'">
        <BookMarked :size="15" :stroke-width="1.8" />
        <span class="table-name">Reference</span>
      </button>
      <button class="nav-item" :class="{ active: state.page === 'fill' }" @click="state.page = 'fill'">
        <ListChecks :size="15" :stroke-width="1.8" />
        <span class="table-name">Fill</span>
      </button>
      <button class="nav-item" :class="{ active: state.page === 'matrix' }" @click="state.page = 'matrix'">
        <Grid3x3 :size="15" :stroke-width="1.8" />
        <span class="table-name">Matrix</span>
      </button>
      <button class="nav-item" :class="{ active: state.page === 'relations' }" @click="state.page = 'relations'">
        <GitFork :size="15" :stroke-width="1.8" />
        <span class="table-name">Relations</span>
        <span v-if="state.relations.suggestions.length" class="badge" title="Suggestions">
          {{ state.relations.suggestions.length }}
        </span>
      </button>
    </nav>

    <div class="group">
      <div class="group-header">
        <span class="group-title">Tables</span>
        <button class="group-action" title="Import CSV or Excel files" :disabled="state.importing" @click="pickAndImport">
          <LoaderCircle v-if="state.importing" :size="14" class="spin" />
          <Plus v-else :size="14" />
        </button>
      </div>
      <button
        v-for="table in state.tables"
        :key="table.name"
        class="nav-item"
        :class="{ active: state.page === 'table' && table.name === state.selectedTable }"
        @click="showTable(table.name)"
      >
        <Table2 :size="15" :stroke-width="1.8" />
        <span class="table-name">{{ table.name }}</span>
        <span class="table-rows">{{ table.rows.toLocaleString() }}</span>
      </button>
      <p v-if="!state.tables.length" class="empty-hint">No tables yet.</p>
    </div>
  </aside>
</template>

<style scoped>
.sidebar {
  display: flex;
  flex-direction: column;
  gap: 18px;
  width: 244px;
  flex: none;
  padding: 14px 10px 12px 14px;
  overflow-y: auto;
}

.workspace {
  display: flex;
  flex-direction: column;
  padding: 2px 4px;
}

.workspace-name {
  font-weight: 600;
  font-size: 14px;
}

.workspace-sub {
  color: var(--text-3);
  font-size: 12px;
}

.group {
  display: flex;
  flex-direction: column;
  gap: 1px;
}

.group-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-right: 4px;
}

.group-title {
  padding: 2px 6px 6px;
  color: var(--text-2);
  font-size: 12px;
  font-weight: 500;
}

.group-action {
  display: grid;
  place-items: center;
  width: 22px;
  height: 22px;
  margin-bottom: 4px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--text-2);
}

.group-action:hover:not(:disabled) {
  background: var(--hover);
  color: var(--text-1);
}

.nav-item {
  display: flex;
  align-items: center;
  gap: 9px;
  min-height: 30px;
  padding: 4px 8px;
  border: 0;
  border-radius: var(--radius);
  background: transparent;
  color: var(--text-1);
  text-align: left;
}

.nav-item svg {
  color: var(--text-2);
  flex: none;
}

.nav-item:hover {
  background: var(--hover);
}

.nav-item.active {
  background: var(--selected);
  font-weight: 500;
}

.table-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.table-rows {
  color: var(--text-3);
  font-size: 11.5px;
  font-weight: 400;
  font-variant-numeric: tabular-nums;
}

.badge {
  min-width: 18px;
  padding: 0 5px;
  border-radius: 999px;
  background: var(--text-1);
  color: var(--panel);
  font-size: 11px;
  font-weight: 500;
  text-align: center;
}

.empty-hint {
  margin: 0;
  padding: 4px 8px;
  color: var(--text-3);
  font-size: 12px;
}
</style>
