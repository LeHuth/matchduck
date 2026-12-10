<script setup lang="ts">
import { computed } from "vue";
import { CircleAlert, CircleCheck, X } from "lucide-vue-next";
import { showTable, state } from "../store";
import type { ImportOutcome } from "../types";

const props = defineProps<{ outcomes: ImportOutcome[] }>();

const failedCount = computed(() => props.outcomes.filter((outcome) => outcome.status === "failed").length);

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** DuckDB's errors are long; the first line says what went wrong, the rest is detail. */
function firstLine(text: string): string {
  return text.split("\n")[0];
}
</script>

<template>
  <section class="report" :class="{ failed: failedCount }">
    <header>
      <span class="title">
        Imported {{ outcomes.length - failedCount }} of {{ outcomes.length }}
        {{ outcomes.length === 1 ? "table" : "tables" }}
      </span>
      <button class="icon-button" title="Dismiss" @click="state.lastImport = null"><X :size="13" /></button>
    </header>
    <ul>
      <li v-for="outcome in outcomes" :key="`${outcome.path}|${outcome.sheet}`">
        <template v-if="outcome.status === 'imported'">
          <CircleCheck :size="14" class="good" />
          <span>
            <button class="link" @click="showTable(outcome.table)">{{ outcome.table }}</button>
            <span class="muted">
              ← {{ fileName(outcome.path) }}<template v-if="outcome.sheet"> › {{ outcome.sheet }}</template> ·
              {{ outcome.rows.toLocaleString() }} rows
            </span>
            <span v-if="outcome.encoding === 'Latin-1'" class="encoding">read as Latin-1</span>
            <span
              v-if="outcome.textColumns.length"
              class="encoding"
              title="Some values in these columns aren't numbers or dates, such as '-', so the columns keep every value as text."
            >
              kept as text: {{ outcome.textColumns.join(", ") }}
            </span>
          </span>
        </template>
        <template v-else>
          <CircleAlert :size="14" class="bad" />
          <details>
            <summary>
              <span class="file">
                {{ fileName(outcome.path) }}<template v-if="outcome.sheet"> › {{ outcome.sheet }}</template>
              </span>
              <span class="bad">: {{ firstLine(outcome.error) }}</span>
            </summary>
            <pre class="mono">{{ outcome.error }}</pre>
          </details>
        </template>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.report {
  margin: var(--space-sm) var(--space-md) 0;
  padding: var(--space-xs) var(--space-sm) var(--space-sm);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.report.failed {
  border-color: var(--bad-border);
}

header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-xxs);
}

.title {
  font-weight: 500;
}

ul {
  display: grid;
  gap: var(--space-xxs);
  margin: 0;
  padding: 0;
  list-style: none;
}

li {
  display: flex;
  align-items: flex-start;
  gap: var(--space-xs);
  overflow-wrap: anywhere;
}

li > svg {
  flex: none;
  margin-top: var(--space-xxs);
}

.good {
  color: var(--good);
}

.bad {
  color: var(--bad);
}

.link {
  padding: 0;
  border: 0;
  background: none;
  font-weight: 500;
  text-decoration: underline;
  text-decoration-color: var(--ink-tertiary);
  text-underline-offset: 2px;
}

.encoding {
  margin-left: var(--space-xs);
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  background: var(--warn-band);
  color: var(--warn);
  font-size: var(--text-caption);
}

summary {
  cursor: pointer;
}

.file {
  font-weight: 500;
}

pre {
  margin: var(--space-xs) 0 0;
  padding: var(--space-xs) var(--space-sm);
  border-radius: var(--radius-md);
  background: var(--surface-1);
  white-space: pre-wrap;
}
</style>
