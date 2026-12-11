<script setup lang="ts">
import { computed } from "vue";
import { X } from "lucide-vue-next";
import TeamFileLists from "./TeamFileLists.vue";
import { state } from "../store";
import type { TeamReport } from "../store";
import type { LoadCounts } from "../types";

/** What opening a team file did, shown until dismissed. */
const props = defineProps<{ report: TeamReport }>();

const plural = (count: number, one: string, several: string) => `${count.toLocaleString()} ${count === 1 ? one : several}`;

const view = computed(() => {
  const report = props.report;
  if (report.kind === "decisions") {
    const loaded = report.report;
    const sum = (key: keyof LoadCounts) => loaded.decisions[key] + loaded.assessments[key];
    const conflicts = sum("conflicts");
    const parts = [
      `${sum("new").toLocaleString()} added`,
      `${sum("same").toLocaleString()} already here`,
      conflicts
        ? `${conflicts.toLocaleString()} ${loaded.mode === "keepMine" ? "kept as you had them" : "replaced by the file's"}`
        : "",
      `${sum("skipped").toLocaleString()} skipped`,
    ].filter(Boolean);
    return {
      title: `Loaded the decisions of ${loaded.customerSummary.customer}`,
      summary: `Decisions and assessments: ${parts.join(", ")}.`,
      outdated: [] as string[],
      warnings: loaded.warnings,
      skipped: loaded.skipped,
      differences: loaded.resultDifferences,
    };
  }
  const result = report.result;
  if (result.customer) {
    const counts = result.customer.counts;
    return {
      title: `Opened the package of ${result.customer.customer}`,
      summary:
        `The fill ran: ${plural(counts.auto, "theater", "theaters")} filled automatically, ${counts.review.toLocaleString()} ` +
        `to review, ${counts.none.toLocaleString()} without a match.`,
      outdated: [] as string[],
      warnings: result.warnings,
      skipped: result.skipped,
      differences: [],
    };
  }
  const reference = result.reference;
  return {
    title: "Opened the reference file",
    summary: reference
      ? `The reference has ${plural(reference.numbers.total, "number", "numbers")} from ` +
        `${plural(reference.sources.length, "source", "sources")}: ${reference.sources.map((source) => source.name).join(", ")}.`
      : "",
    outdated: result.outdatedCustomers,
    warnings: result.warnings,
    skipped: result.skipped,
    differences: [],
  };
});

const troubled = computed(
  () => view.value.warnings.length || view.value.skipped.length || view.value.differences.length || view.value.outdated.length,
);
</script>

<template>
  <section class="report" :class="{ failed: troubled }">
    <header>
      <span class="title">{{ view.title }}</span>
      <button class="icon-button" title="Dismiss" @click="state.teamReport = null"><X :size="13" /></button>
    </header>
    <p v-if="view.summary">{{ view.summary }}</p>
    <p v-if="view.outdated.length" class="warn">
      The counts of {{ view.outdated.join(", ") }} are from the old reference. On the Fill page, click
      <strong>Run again</strong> for {{ view.outdated.length === 1 ? "it" : "each" }}.
    </p>
    <TeamFileLists
      :warnings="view.warnings"
      :skipped="view.skipped"
      skipped-title="Not added"
      :differences="view.differences"
      differences-title="Numbers of the script that differ from the file"
    />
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

p {
  margin: 0;
  overflow-wrap: anywhere;
}

.warn {
  margin-top: var(--space-xxs);
  color: var(--warn);
}
</style>
