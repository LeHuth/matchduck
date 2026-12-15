<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import { Grid3x3 } from "lucide-vue-next";
import ModalDialog from "./ModalDialog.vue";
import SelectMenu from "./SelectMenu.vue";
import { tableSelectGroups } from "../tableGroups";
import { addFillToMatrix, state } from "../store";
import type { FillSource } from "../types";

/** Adds a customer that has a fill run to the matching matrix, by the numbers of the fill. */
const props = defineProps<{ customer: string }>();
const emit = defineEmits<{ close: [] }>();

const columnsOf = (table: string) => state.tables.find((candidate) => candidate.name === table)?.columns ?? [];
const columnOptions = (table: string) => columnsOf(table).map((column) => ({ value: column.name, label: column.name }));
const ffaColumn = (table: string) => columnsOf(table).find((column) => /ffa/i.test(column.name))?.name ?? "";
const kinoIdColumn = (table: string) =>
  columnsOf(table).find((column) => /kino.?id/i.test(column.name) && !/ffa/i.test(column.name))?.name ?? "";

/** The first SHARC table that has both columns, so the usual workbook needs no picking. */
const sharcTable = state.tables.find((table) => /^sharc/i.test(table.name) && ffaColumn(table.name) && kinoIdColumn(table.name))?.name ?? "";
const source = reactive<FillSource>({
  customer: props.customer,
  sharcTable,
  sharcKey: ffaColumn(sharcTable),
  sharcIdColumn: kinoIdColumn(sharcTable),
});
const error = ref<string | null>(null);
const complete = computed(() => Boolean(source.sharcTable && source.sharcKey && source.sharcIdColumn));

function pickTable(table: string) {
  source.sharcTable = table;
  source.sharcKey = ffaColumn(table);
  source.sharcIdColumn = kinoIdColumn(table);
}

async function add() {
  if (!complete.value || state.addingToMatrix) return;
  error.value = await addFillToMatrix({ ...source });
  if (!error.value) emit("close");
}
</script>

<template>
  <ModalDialog :title="`Add ${customer} to the matching matrix`" @close="emit('close')">
    <p class="hint">
      Pairs each theater with the SHARC cinema that has its FFA number: the number the theater has, or else the one the
      fill sets, including numbers the assistant accepted that nobody confirmed yet. Only clear 1:1 pairs go in;
      ambiguous ones are listed on the Matrix page.
    </p>
    <div class="fields">
      <label class="row">
        <span class="label">SHARC table</span>
        <SelectMenu
          :model-value="source.sharcTable"
          :groups="tableSelectGroups(state.tables, source.sharcTable)"
          placeholder="Choose a table"
          @update:model-value="pickTable"
        />
      </label>
      <label class="row">
        <span class="label">FFA number</span>
        <SelectMenu
          v-model="source.sharcKey"
          :options="columnOptions(source.sharcTable)"
          :disabled="!source.sharcTable"
          placeholder="Choose a column"
        />
      </label>
      <label class="row">
        <span class="label">Kino ID</span>
        <SelectMenu
          v-model="source.sharcIdColumn"
          :options="columnOptions(source.sharcTable)"
          :disabled="!source.sharcTable"
          placeholder="Choose a column"
        />
      </label>
    </div>
    <p class="hint">
      The matrix keeps the pairs as they are now. After more decisions or a new run, add {{ customer }} again; that
      replaces its pairs.
    </p>
    <p v-if="error" class="error">{{ error }}</p>

    <template #footer>
      <button class="pill" @click="emit('close')">Cancel</button>
      <button class="pill active" :disabled="!complete || state.addingToMatrix" @click="add">
        <Grid3x3 :size="13" /> Add to matrix
      </button>
    </template>
  </ModalDialog>
</template>

<style scoped>
.fields {
  display: grid;
  gap: var(--space-xs);
  margin: var(--space-sm) 0;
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
  margin: var(--space-sm) 0 0;
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
