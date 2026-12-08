<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { ChevronDown, ChevronRight, Eye, FolderOpen } from "lucide-vue-next";
import { exportFill, previewFillScript, state } from "../store";
import { pickDirectory } from "../pickFiles";
import type { FillCustomer } from "../types";

/** The scripts for the customer's database: preview, target table, and export to a folder. */
const props = defineProps<{ customer: FillCustomer }>();

const fill = state.fill;
const showTarget = ref(false);
const busy = ref<"preview" | "export" | null>(null);
const error = ref<string | null>(null);

const targetFields: { field: keyof typeof fill.target; label: string }[] = [
  { field: "table", label: "Table" },
  { field: "idColumn", label: "Key column" },
  { field: "ffaColumn", label: "Number column" },
];

/** Counted in the loaded review rows, which the store loads with every customer. */
const openInReview = computed(() => fill.rows.review?.filter((row) => !row.decision).length ?? null);
const targetComplete = computed(() => targetFields.every(({ field }) => fill.target[field].trim()));
const ready = computed(() => Boolean(props.customer.ranAt) && targetComplete.value && !busy.value && !fill.running);

watch(() => ({ ...fill.target }), () => (fill.preview = null));

async function preview() {
  if (!ready.value) return;
  busy.value = "preview";
  error.value = await previewFillScript();
  busy.value = null;
}

async function exportFiles() {
  if (!ready.value) return;
  const directory = await pickDirectory();
  if (!directory) return;
  busy.value = "export";
  error.value = await exportFill(directory);
  busy.value = null;
}
</script>

<template>
  <section class="card">
    <div class="card-header">
      <span class="card-title">Export</span>
      <span class="spacer" />
      <button v-if="fill.preview === null" class="pill" :disabled="!ready" @click="preview"><Eye :size="13" /> Preview script</button>
      <button v-else class="pill" @click="fill.preview = null">Hide script</button>
      <button class="pill active" :disabled="!ready" @click="exportFiles"><FolderOpen :size="13" /> Export</button>
    </div>

    <p>
      The script sets the FFA number of <strong>{{ customer.counts.toFill.toLocaleString() }}</strong>
      {{ customer.counts.toFill === 1 ? "theater" : "theaters" }} that have none.
      <template v-if="openInReview">
        {{ openInReview.toLocaleString() }} {{ openInReview === 1 ? "theater is" : "theaters are" }} still open in the
        review; the script leaves {{ openInReview === 1 ? "it" : "them" }} unchanged.
      </template>
    </p>
    <p v-if="customer.counts.toFillAssistant" class="warn">
      {{ customer.counts.toFillAssistant.toLocaleString() }} of these
      {{ customer.counts.toFillAssistant === 1 ? "was" : "were" }} accepted by the assistant and not confirmed by a person.
      The script marks {{ customer.counts.toFillAssistant === 1 ? "it" : "them" }} in the comments.
    </p>
    <p class="muted note">
      It never changes a theater that has a number: every <code>UPDATE</code> also checks that the number is still 0 in
      the customer's database. Export writes the script, an undo script, a report of every theater, and the conflicts with
      the reference (both <code>.csv</code>).
    </p>

    <button class="toggle" @click="showTarget = !showTarget">
      <ChevronDown v-if="showTarget" :size="14" />
      <ChevronRight v-else :size="14" />
      Target table
      <span class="mono muted">{{ fill.target.table }} · {{ fill.target.idColumn }} · {{ fill.target.ffaColumn }}</span>
    </button>
    <div v-if="showTarget" class="target">
      <label v-for="{ field, label } in targetFields" :key="field" class="row">
        <span class="label">{{ label }}</span>
        <input v-model="fill.target[field]" class="mono" spellcheck="false" :class="{ missing: !fill.target[field].trim() }" />
      </label>
    </div>

    <p v-if="error" class="error">{{ error }}</p>
    <pre v-if="fill.preview !== null" class="script mono">{{ fill.preview }}</pre>

    <div v-if="fill.exported" class="exported">
      <div class="strong">Written</div>
      <div v-for="path in [fill.exported.script, fill.exported.undoScript, fill.exported.report, fill.exported.conflicts]" :key="path" class="mono path">
        {{ path }}
      </div>
      <p class="muted">
        {{ fill.exported.filled.toLocaleString() }} filled<template v-if="fill.exported.filledAssistant">
          ({{ fill.exported.filledAssistant.toLocaleString() }} by the assistant, not confirmed)</template>,
        {{ fill.exported.differs.toLocaleString() }} differ,
        {{ fill.exported.reviewOpen.toLocaleString() }} open in the review, {{ fill.exported.rejected.toLocaleString() }}
        rejected, {{ fill.exported.noMatch.toLocaleString() }} without a match. Run the undo script to set the numbers
        back to 0.
      </p>
    </div>
  </section>
</template>

<style scoped>
p {
  margin: 0;
}

.note {
  margin-top: 4px;
  font-size: 12px;
}

.warn {
  margin-top: 4px;
  color: var(--warn);
}

.toggle {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  margin: 10px 0 0 -4px;
  padding: 0 4px 0 0;
  border: 0;
  background: none;
  color: var(--text-1);
  font-weight: 500;
}

.toggle svg {
  color: var(--text-2);
}

.toggle .mono {
  font-weight: 400;
}

.target {
  display: grid;
  gap: 6px;
  max-width: 420px;
  margin-top: 6px;
}

.row {
  display: grid;
  grid-template-columns: 110px minmax(0, 1fr);
  align-items: center;
  gap: 10px;
}

.label {
  color: var(--text-2);
  font-weight: 500;
}

input {
  height: 28px;
  min-width: 0;
  padding: 0 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

input:focus {
  outline: none;
  border-color: var(--focus);
}

input.missing {
  border-color: var(--warn);
}

.error {
  margin-top: 10px;
  color: var(--bad);
  font-size: 12px;
  overflow-wrap: anywhere;
}

.script {
  max-height: 420px;
  margin: 10px 0 0;
  padding: 10px 12px;
  overflow: auto;
  border-radius: var(--radius);
  background: var(--band);
  white-space: pre;
}

.exported {
  display: grid;
  gap: 2px;
  margin-top: 10px;
  padding: 8px 12px;
  border-radius: var(--radius);
  background: var(--band);
}

.strong {
  font-weight: 500;
}

.path {
  overflow-wrap: anywhere;
}

.exported p {
  margin-top: 4px;
  font-size: 12px;
}
</style>
