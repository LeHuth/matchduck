<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Plus, X } from "lucide-vue-next";
import ModalDialog from "./ModalDialog.vue";
import TheaterSourceForm, { theaterSourceComplete } from "./TheaterSourceForm.vue";
import { setReferenceSource, state } from "../store";
import type { ReferenceSource, TheaterSource } from "../types";

/** Adds a reference source, or edits one when `source` is given. */
const props = defineProps<{ source: ReferenceSource | null }>();
const emit = defineEmits<{ close: [] }>();

let nextKey = 0;
const name = ref(props.source?.name ?? "");
const forms = ref((props.source?.tables ?? [null]).map((table) => ({ key: nextKey++, table: table as TheaterSource | null })));
const error = ref<string | null>(null);

const complete = computed(() => Boolean(name.value.trim()) && forms.value.every((form) => theaterSourceComplete(form.table)));

// A new source is named after the prefix of its first table until the user types a name.
watch(
  () => forms.value[0]?.table,
  (table, previous) => {
    if (props.source || !table) return;
    const prefix = (source: TheaterSource | null | undefined) =>
      source ? (source.kind === "flat" ? source.table : source.theater).split("_")[0].toUpperCase() : "";
    if (!name.value || name.value === prefix(previous)) name.value = prefix(table);
  },
);

async function save() {
  if (!complete.value || state.changingReference) return;
  error.value = await setReferenceSource({
    name: name.value.trim(),
    tables: forms.value.map((form) => form.table as TheaterSource),
  });
  if (!error.value) emit("close");
}
</script>

<template>
  <ModalDialog :title="source ? `Edit ${source.name}` : 'Add a reference source'" @close="emit('close')">
    <label class="field">
      <span class="label">Name</span>
      <input v-model="name" placeholder="e.g. SHARC" spellcheck="false" :disabled="Boolean(source)" @keydown.enter="save" />
      <span class="hint">
        {{ source ? "Saving replaces the source's rows." : "Adding a source with the name of an existing one replaces it." }}
      </span>
    </label>

    <div v-for="(form, index) in forms" :key="form.key" class="table-form">
      <div v-if="forms.length > 1" class="table-header">
        <span class="label">Table {{ index + 1 }}</span>
        <button class="icon-button" title="Remove this table" @click="forms.splice(index, 1)"><X :size="13" /></button>
      </div>
      <TheaterSourceForm v-model="form.table" />
    </div>

    <div class="more">
      <button class="pill" @click="forms.push({ key: nextKey++, table: null })"><Plus :size="13" /> Add another table</button>
      <span class="hint">
        For exports that come as several sheets, such as SHARC's cinema and hall sheets. A cinema in several tables
        counts once.
      </span>
    </div>

    <p v-if="error" class="error">{{ error }}</p>

    <template #footer>
      <button class="pill" @click="emit('close')">Cancel</button>
      <button class="pill active" :disabled="!complete || state.changingReference" @click="save">
        {{ source ? "Save and reload" : "Add source" }}
      </button>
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

.table-form {
  padding: var(--space-sm) 0;
  border-top: 1px solid var(--hairline);
}

.table-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: var(--control-height);
  margin-bottom: var(--space-xxs);
}

.more {
  display: flex;
  align-items: center;
  gap: var(--space-sm);
  padding-top: var(--space-sm);
  border-top: 1px solid var(--hairline);
}

.error {
  margin: var(--space-sm) 0 0;
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
