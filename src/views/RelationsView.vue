<script setup lang="ts">
import { computed, reactive } from "vue";
import { Check, CircleAlert, Plus, Trash2, X } from "lucide-vue-next";
import { addRelation, applyKeys, dismissSuggestion, removeRelation, state } from "../store";
import type { Relation } from "../types";

const draft = reactive<Relation>({ table: "", column: "", refTable: "", refColumn: "" });

const columnsOf = (table: string) => state.tables.find((candidate) => candidate.name === table)?.columns ?? [];
const draftComplete = computed(() => Boolean(draft.table && draft.column && draft.refTable && draft.refColumn));
const waitingForKeys = computed(() => state.relations.relations.some((relation) => !relation.problem && !relation.hasKey));

function describe(relation: Relation): string {
  return `${relation.table}.${relation.column} → ${relation.refTable}.${relation.refColumn}`;
}

async function addDraft() {
  await addRelation({ ...draft });
  Object.assign(draft, { table: "", column: "", refTable: "", refColumn: "" });
}
</script>

<template>
  <div class="relations">
    <header>
      <h1>Relations</h1>
      <p class="muted">
        Each relation becomes a foreign key in the database, so Beekeeper and other tools can follow it from a row to the
        row it points to. A relation whose data doesn't allow a key stays here with the reason.
      </p>
    </header>

    <section v-if="state.relations.suggestions.length" class="card">
      <div class="card-header">
        <span class="card-title">Suggestions</span>
        <span class="muted">from column names</span>
      </div>
      <ul class="rows">
        <li v-for="suggestion in state.relations.suggestions" :key="describe(suggestion)">
          <span class="relation">{{ describe(suggestion) }}</span>
          <button class="pill" :disabled="state.changingRelations" @click="addRelation(suggestion)">
            <Plus :size="13" /> Add
          </button>
          <button class="icon-button" title="Dismiss" :disabled="state.changingRelations" @click="dismissSuggestion(suggestion)">
            <X :size="13" />
          </button>
        </li>
      </ul>
    </section>

    <section class="card">
      <div class="card-header">
        <span class="card-title">Relations</span>
        <span class="spacer" />
        <button v-if="waitingForKeys" class="pill" :disabled="state.changingRelations" @click="applyKeys()">
          Write keys to the database
        </button>
      </div>
      <p v-if="!state.relations.relations.length" class="muted">No relations yet. Add a suggestion or define one below.</p>
      <ul class="rows">
        <li v-for="relation in state.relations.relations" :key="describe(relation)">
          <Check v-if="relation.hasKey" :size="14" class="good" />
          <CircleAlert v-else :size="14" class="warn" />
          <span class="relation-detail">
            <span class="relation">{{ describe(relation) }}</span>
            <span v-if="relation.hasKey" class="status good">Foreign key in the database</span>
            <span v-else-if="relation.problem" class="status warn">No key: {{ relation.problem }}</span>
            <span v-else class="status warn">The key isn't in the database yet, for example because another tool held the file.</span>
          </span>
          <button class="icon-button" title="Remove" :disabled="state.changingRelations" @click="removeRelation(relation)">
            <Trash2 :size="13" />
          </button>
        </li>
      </ul>
    </section>

    <section class="card">
      <div class="card-header">
        <span class="card-title">Add a relation</span>
      </div>
      <div class="form">
        <select v-model="draft.table" @change="draft.column = ''">
          <option value="" disabled>Table</option>
          <option v-for="table in state.tables" :key="table.name">{{ table.name }}</option>
        </select>
        <select v-model="draft.column" :disabled="!draft.table">
          <option value="" disabled>Column</option>
          <option v-for="column in columnsOf(draft.table)" :key="column.name">{{ column.name }}</option>
        </select>
        <span class="muted">→</span>
        <select v-model="draft.refTable" @change="draft.refColumn = ''">
          <option value="" disabled>Points to table</option>
          <option v-for="table in state.tables" :key="table.name">{{ table.name }}</option>
        </select>
        <select v-model="draft.refColumn" :disabled="!draft.refTable">
          <option value="" disabled>Column</option>
          <option v-for="column in columnsOf(draft.refTable)" :key="column.name">{{ column.name }}</option>
        </select>
        <button class="pill active" :disabled="!draftComplete || state.changingRelations" @click="addDraft">Add</button>
      </div>
    </section>
  </div>
</template>

<style scoped>
.relations {
  display: grid;
  gap: 12px;
  max-width: 860px;
}

h1 {
  margin: 0 0 4px;
  font-size: 18px;
  font-weight: 500;
}

p {
  margin: 0;
}

.rows {
  display: grid;
  gap: 2px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.rows li {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 5px 0;
  border-bottom: 1px solid var(--border);
}

.rows li:last-child {
  border-bottom: 0;
}

.rows li > svg {
  flex: none;
  margin-top: 3px;
}

.relation {
  flex: 1;
  font-family: var(--mono);
  font-size: 12px;
  overflow-wrap: anywhere;
}

.relation-detail {
  display: grid;
  flex: 1;
  gap: 2px;
  min-width: 0;
}

.status {
  font-size: 12px;
  overflow-wrap: anywhere;
}

.good {
  color: var(--good);
}

.warn {
  color: var(--warn);
}

.form {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

select {
  height: 28px;
  min-width: 150px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
}
</style>
