<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Play } from "lucide-vue-next";
import ModalDialog from "./ModalDialog.vue";
import TheaterSourceForm, { theaterSourceComplete } from "./TheaterSourceForm.vue";
import { runFill, state } from "../store";
import type { FillCustomer, TheaterSource } from "../types";

/** Adds a customer and runs its fill, or changes the tables of `customer` and runs it again. */
const props = defineProps<{ customer: FillCustomer | null }>();
const emit = defineEmits<{ close: [] }>();

const name = ref(props.customer?.customer ?? "");
const source = ref<TheaterSource | null>(props.customer?.source ?? null);
const error = ref<string | null>(null);

const referenceEmpty = computed(() => !state.reference.numbers.total);
const complete = computed(() => Boolean(name.value.trim()) && theaterSourceComplete(source.value));

// A new customer is named after the prefix of its table until the user types a name.
watch(source, (table, previous) => {
  if (props.customer || !table) return;
  const prefix = (value: TheaterSource | null) =>
    value ? (value.kind === "flat" ? value.table : value.theater).split("_")[0].toUpperCase() : "";
  if (!name.value || name.value === prefix(previous)) name.value = prefix(table);
});

async function run() {
  if (!complete.value || referenceEmpty.value || state.fill.running) return;
  error.value = await runFill(name.value.trim(), source.value as TheaterSource);
  if (!error.value) emit("close");
}

function openReference() {
  emit("close");
  state.page = "reference";
}
</script>

<template>
  <ModalDialog :title="customer ? `Tables of ${customer.customer}` : 'Add a customer'" @close="emit('close')">
    <label class="field">
      <span class="label">Customer</span>
      <input v-model="name" placeholder="e.g. TOBIS" spellcheck="false" :disabled="Boolean(customer)" @keydown.enter="run" />
      <span class="hint">
        {{
          customer
            ? "Running again keeps the decisions."
            : "Adding a customer with the name of an existing one replaces its tables and keeps its decisions."
        }}
      </span>
    </label>

    <div class="table-form">
      <TheaterSourceForm v-model="source" />
    </div>

    <p v-if="referenceEmpty" class="warn">
      The reference has no FFA numbers yet, so there is nothing to fill in from. Add its sources first.
    </p>
    <p v-if="error" class="error">{{ error }}</p>

    <template #footer>
      <button class="pill" @click="emit('close')">Cancel</button>
      <button v-if="referenceEmpty" class="pill active" @click="openReference">Open Reference</button>
      <button v-else class="pill active" :disabled="!complete || state.fill.running" @click="run">
        <Play :size="13" /> Run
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
  padding-top: var(--space-sm);
  border-top: 1px solid var(--hairline);
}

.warn {
  margin: var(--space-sm) 0 0;
  color: var(--warn);
}

.error {
  margin: var(--space-sm) 0 0;
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
