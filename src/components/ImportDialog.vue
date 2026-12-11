<script setup lang="ts">
import { computed, ref } from "vue";
import ModalDialog from "./ModalDialog.vue";
import { cancelImport, changeImportPrefix, confirmImport } from "../store";
import type { ImportPlan } from "../types";

const props = defineProps<{ plan: ImportPlan }>();

const prefix = ref(props.plan.prefix);
const importable = computed(() => props.plan.files.filter((file) => !file.error).length);
const replacing = computed(() => props.plan.files.filter((file) => file.replaces).length);
const colliding = computed(() => props.plan.files.some((file) => file.collides));

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}
</script>

<template>
  <ModalDialog :title="`Import ${importable} ${importable === 1 ? 'table' : 'tables'}`" @close="cancelImport">
    <label class="field">
      <span class="label">Source prefix</span>
      <input
        v-model="prefix"
        class="mono"
        placeholder="e.g. sharc"
        spellcheck="false"
        @input="changeImportPrefix(prefix)"
        @keydown.enter="confirmImport"
      />
      <span class="hint">
        Names the database the files come from, so tables from different databases don't replace each other. Leave it
        empty for no prefix.
      </span>
    </label>

    <ul class="files">
      <li v-for="file in plan.files" :key="`${file.path}|${file.sheet}`">
        <span class="file" :title="file.path">
          {{ fileName(file.path) }}<template v-if="file.sheet"> › {{ file.sheet }}</template>
        </span>
        <template v-if="file.error">
          <span class="error">{{ file.error }}</span>
        </template>
        <template v-else>
          <span class="muted">→</span>
          <span class="table mono">{{ file.table }}</span>
          <span v-if="file.collides" class="tag bad">same name as another table here</span>
          <span v-else-if="file.replaces" class="tag warn">replaces the existing table</span>
        </template>
      </li>
    </ul>
    <p v-if="colliding" class="note bad">
      Two files or sheets get the same table name; the later one replaces the earlier. Import them separately with
      different prefixes.
    </p>
    <p v-else-if="replacing" class="note muted">
      {{ replacing }} {{ replacing === 1 ? "table is" : "tables are" }} replaced; relations to {{ replacing === 1 ? "it" : "them" }}
      stay.
    </p>

    <template #footer>
      <button class="pill" @click="cancelImport">Cancel</button>
      <button class="pill active" :disabled="!importable" @click="confirmImport">Import</button>
    </template>
  </ModalDialog>
</template>

<style scoped>
.field {
  display: grid;
  gap: var(--space-xxs);
  margin-bottom: var(--space-sm);
}

.label {
  font-weight: 500;
}

input {
  height: var(--control-height);
  padding: 0 var(--space-sm);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-md);
}

input:focus {
  outline: none;
  border-color: var(--hairline-strong);
}

.hint {
  color: var(--ink-tertiary);
  font-size: var(--text-caption);
}

.files {
  display: grid;
  gap: var(--space-xxs);
  max-height: 260px;
  margin: 0;
  padding: 0;
  overflow: auto;
  list-style: none;
}

.files li {
  display: flex;
  align-items: baseline;
  gap: var(--space-xs);
  min-width: 0;
}

.file {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.error {
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

.table {
  font-weight: 500;
  overflow-wrap: anywhere;
}

.tag {
  flex: none;
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  font-size: var(--text-caption);
}

.tag.warn {
  background: var(--warn-band);
  color: var(--warn);
}

.tag.bad,
.note.bad {
  color: var(--bad);
}

.tag.bad {
  background: var(--bad-band);
}

.note {
  margin: var(--space-sm) 0 0;
  font-size: var(--text-caption);
}
</style>
