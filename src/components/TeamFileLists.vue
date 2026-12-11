<script setup lang="ts">
import { CircleAlert, TriangleAlert } from "lucide-vue-next";
import type { ResultDifference, SkippedEntry } from "../types";

/** The warnings, skipped entries, and script differences of a team file, as lists. */
defineProps<{
  warnings: string[];
  skipped: SkippedEntry[];
  /** Says what the skipped entries are, such as "Not added". */
  skippedTitle: string;
  differences?: ResultDifference[];
  differencesTitle?: string;
}>();

const number = (value: number | null) => (value === null ? "no number" : String(value));
</script>

<template>
  <div v-if="warnings.length || skipped.length || differences?.length" class="lists">
    <ul v-if="warnings.length" class="lines">
      <li v-for="warning in warnings" :key="warning">
        <TriangleAlert :size="14" class="warn" />
        <span class="warn">{{ warning }}</span>
      </li>
    </ul>

    <div v-if="skipped.length">
      <div class="list-title">{{ skippedTitle }} ({{ skipped.length.toLocaleString() }})</div>
      <ul class="lines scroll">
        <li v-for="entry in skipped" :key="`${entry.what}|${entry.theaterId}`">
          <CircleAlert :size="14" class="muted" />
          <span>
            <span class="mono muted">ID {{ entry.theaterId }}</span>
            <span class="muted">{{ entry.what === "decision" ? " decision: " : " assessment: " }}</span>
            {{ entry.reason }}
          </span>
        </li>
      </ul>
    </div>

    <div v-if="differences?.length">
      <div class="list-title">{{ differencesTitle }} ({{ differences.length.toLocaleString() }})</div>
      <ul class="lines scroll">
        <li v-for="difference in differences" :key="difference.theaterId">
          <span>
            <span class="strong">{{ difference.name || "no name" }}</span>
            <span class="mono muted"> ID {{ difference.theaterId }}</span>:
            the file has <span class="mono">{{ number(difference.inFile) }}</span>, the script here
            <span class="mono">{{ number(difference.here) }}</span>
          </span>
        </li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.lists {
  display: grid;
  gap: var(--space-sm);
  margin-top: var(--space-sm);
}

.list-title {
  margin-bottom: var(--space-xxs);
  font-weight: 500;
}

.lines {
  display: grid;
  gap: var(--space-xxs);
  margin: 0;
  padding: 0;
  list-style: none;
}

.lines.scroll {
  max-height: 220px;
  overflow: auto;
}

.lines li {
  display: flex;
  align-items: flex-start;
  gap: var(--space-xs);
  overflow-wrap: anywhere;
}

.lines li > svg {
  flex: none;
  margin-top: var(--space-xxs);
}

.warn {
  color: var(--warn);
}

.strong {
  font-weight: 500;
}
</style>
