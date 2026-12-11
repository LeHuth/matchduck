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
    <p v-if="customer.outdated" class="warn">
      The reference changed after the last run. Run the fill again before you export; the script would be from the old
      reference.
    </p>
    <p v-if="customer.counts.toFillAssistant" class="warn">
      {{ customer.counts.toFillAssistant.toLocaleString() }} of these
      {{ customer.counts.toFillAssistant === 1 ? "was" : "were" }} accepted by the assistant and not confirmed by a person.
      The script marks {{ customer.counts.toFillAssistant === 1 ? "it" : "them" }} in the comments.
    </p>
    <p class="muted note">
      It never changes a theater that has a number: every <code>UPDATE</code> also checks that the number is still 0 in
      the customer's database. Export writes the script, an undo script, a report of every theater, the conflicts with
      the reference (both <code>.csv</code>), and the decisions file (<code>.json</code>). If a coordinator sent you this
      customer, send them the whole folder.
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
      <div
        v-for="path in [fill.exported.script, fill.exported.undoScript, fill.exported.report, fill.exported.conflicts, fill.exported.decisions]"
        :key="path"
        class="mono path"
      >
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
  margin-top: var(--space-xxs);
  font-size: var(--text-caption);
}

.warn {
  margin-top: var(--space-xxs);
  color: var(--warn);
}

.toggle {
  display: inline-flex;
  align-items: center;
  gap: var(--space-xs);
  margin: var(--space-sm) 0 0 calc(-1 * var(--space-xxs));
  padding: 0 var(--space-xxs) 0 0;
  border: 0;
  background: none;
  color: var(--ink);
  font-weight: 500;
}

.toggle svg {
  color: var(--ink-subtle);
}

.toggle .mono {
  font-weight: 400;
}

.target {
  display: grid;
  gap: var(--space-xs);
  max-width: 420px;
  margin-top: var(--space-xs);
}

.row {
  display: grid;
  grid-template-columns: 110px minmax(0, 1fr);
  align-items: center;
  gap: var(--space-sm);
}

.label {
  color: var(--ink-subtle);
  font-weight: 500;
}

input {
  height: var(--control-height);
  min-width: 0;
  padding: 0 var(--space-sm);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-md);
}

input:focus {
  outline: none;
  border-color: var(--hairline-strong);
}

input.missing {
  border-color: var(--warn);
}

.error {
  margin-top: var(--space-sm);
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

.script {
  max-height: 420px;
  margin: var(--space-sm) 0 0;
  padding: var(--space-sm) var(--space-sm);
  overflow: auto;
  border-radius: var(--radius-md);
  background: var(--surface-2);
  white-space: pre;
}

.exported {
  display: grid;
  gap: var(--space-xxs);
  margin-top: var(--space-sm);
  padding: var(--space-xs) var(--space-sm);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.strong {
  font-weight: 500;
}

.path {
  overflow-wrap: anywhere;
}

.exported p {
  margin-top: var(--space-xxs);
  font-size: var(--text-caption);
}
</style>
