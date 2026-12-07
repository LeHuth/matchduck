<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import { Database, Play, Wand2 } from "lucide-vue-next";
import AddToMatrix from "../components/AddToMatrix.vue";
import ResultGrid from "../components/ResultGrid.vue";
import { runQuery, saveQueryAsTable, showTable, state, writeMatchSql } from "../store";
import type { JoinKind, MatchSpec } from "../types";

const spec = reactive<MatchSpec>({
  left: "",
  leftColumn: "",
  right: "",
  rightColumn: "",
  join: "all",
  ignoreZero: true,
});
const tableName = ref("");
const savedTable = ref<string | null>(null);

const joinKinds: { kind: JoinKind; label: string; title: string }[] = [
  { kind: "all", label: "All from both", title: "Every row of both tables, matched where possible" },
  { kind: "left", label: "All from A", title: "Every row of table A, with B's columns where it matches" },
  { kind: "matches", label: "Only matches", title: "Only rows found in both tables" },
];

const columnsOf = (table: string) => state.tables.find((candidate) => candidate.name === table)?.columns ?? [];
const specComplete = computed(() => Boolean(spec.left && spec.leftColumn && spec.right && spec.rightColumn));
const exists = computed(() => state.tables.some((table) => table.name.toLowerCase() === tableName.value.trim().toLowerCase()));

async function save() {
  savedTable.value = await saveQueryAsTable(tableName.value);
}

function runOnShortcut(event: KeyboardEvent) {
  if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
    event.preventDefault();
    runQuery();
  }
}
</script>

<template>
  <div class="query">
    <section class="card">
      <div class="card-header">
        <span class="card-title">Match two tables</span>
        <span class="muted">one row per key; rows that share a key in one table collapse into the first</span>
      </div>
      <div class="sides">
        <span class="side-label">A</span>
        <select v-model="spec.left" @change="spec.leftColumn = ''">
          <option value="" disabled>Table</option>
          <option v-for="table in state.tables" :key="table.name">{{ table.name }}</option>
        </select>
        <select v-model="spec.leftColumn" :disabled="!spec.left">
          <option value="" disabled>Matching field</option>
          <option v-for="column in columnsOf(spec.left)" :key="column.name">{{ column.name }}</option>
        </select>
        <span class="side-label">B</span>
        <select v-model="spec.right" @change="spec.rightColumn = ''">
          <option value="" disabled>Table</option>
          <option v-for="table in state.tables" :key="table.name">{{ table.name }}</option>
        </select>
        <select v-model="spec.rightColumn" :disabled="!spec.right">
          <option value="" disabled>Matching field</option>
          <option v-for="column in columnsOf(spec.right)" :key="column.name">{{ column.name }}</option>
        </select>
      </div>
      <div class="options">
        <div class="segmented">
          <button
            v-for="option in joinKinds"
            :key="option.kind"
            :class="{ active: spec.join === option.kind }"
            :title="option.title"
            @click="spec.join = option.kind"
          >
            {{ option.label }}
          </button>
        </div>
        <label class="check">
          <input v-model="spec.ignoreZero" type="checkbox" />
          Treat 0 as no value
        </label>
        <span class="spacer" />
        <button class="pill active" :disabled="!specComplete || state.query.running" @click="writeMatchSql({ ...spec })">
          <Wand2 :size="13" /> Write SQL and run
        </button>
      </div>
    </section>

    <section class="card">
      <div class="card-header">
        <span class="card-title">SQL</span>
        <span class="muted">DuckDB SQL · Ctrl+Enter runs</span>
        <span class="spacer" />
        <button class="pill" :disabled="!state.query.sql.trim() || state.query.running" @click="runQuery">
          <Play :size="13" /> Run
        </button>
      </div>
      <textarea
        v-model="state.query.sql"
        class="mono editor"
        spellcheck="false"
        placeholder="SELECT * FROM … — or let the match above write it"
        @keydown="runOnShortcut"
      />
    </section>

    <p v-if="state.query.error" class="error mono">{{ state.query.error }}</p>

    <AddToMatrix v-if="state.query.lastMatch && state.query.result" :match="state.query.lastMatch" />

    <section v-if="state.query.result" class="card">
      <div class="card-header">
        <span class="card-title">Result</span>
        <span class="muted">
          <template v-if="state.query.result.truncated">first {{ state.query.result.rows.length.toLocaleString() }} rows</template>
          <template v-else>{{ state.query.result.rows.length.toLocaleString() }} rows</template>
          · {{ state.query.result.columns.length }} columns
        </span>
        <span class="spacer" />
        <input v-model="tableName" class="name-input mono" placeholder="new table name" @keydown.enter="save" />
        <button class="pill" :disabled="!tableName.trim() || state.query.saving" @click="save">
          <Database :size="13" /> {{ exists ? "Replace table" : "Save as table" }}
        </button>
      </div>
      <p v-if="savedTable" class="saved">
        Saved as <button class="link" @click="showTable(savedTable)">{{ savedTable }}</button>, with every row. Match it
        against the next source to grow it.
      </p>
      <p v-if="state.query.result.truncated" class="muted note">
        The window shows the first rows only; saving keeps all of them.
      </p>
      <ResultGrid :result="state.query.result" />
    </section>
  </div>
</template>

<style scoped>
.query {
  display: grid;
  gap: 12px;
  min-width: 0;
}

.sides {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) minmax(0, 1fr);
  align-items: center;
  gap: 8px;
}

.side-label {
  width: 18px;
  color: var(--text-3);
  font-weight: 600;
  text-align: center;
}

select,
.name-input {
  height: 28px;
  min-width: 0;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
}

.options {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  margin-top: 12px;
}

.spacer {
  flex: 1;
}

.check {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  cursor: pointer;
}

.editor {
  width: 100%;
  min-height: 180px;
  padding: 10px 12px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--band);
  resize: vertical;
  line-height: 1.5;
  tab-size: 4;
}

.editor:focus,
.name-input:focus {
  outline: none;
  border-color: var(--focus);
}

.name-input {
  width: 200px;
}

.error {
  margin: 0;
  padding: 10px 12px;
  border: 1px solid #f0d2d0;
  border-radius: 8px;
  background: var(--bad-band);
  color: var(--bad);
  white-space: pre-wrap;
}

.saved {
  margin: 0 0 8px;
}

.note {
  margin: 0 0 8px;
  font-size: 12px;
}

.link {
  padding: 0;
  border: 0;
  background: none;
  font-family: var(--mono);
  font-size: 12px;
  text-decoration: underline;
  text-decoration-color: var(--text-3);
  text-underline-offset: 2px;
}
</style>
