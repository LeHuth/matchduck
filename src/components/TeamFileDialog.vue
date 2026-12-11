<script setup lang="ts">
import { computed } from "vue";
import ModalDialog from "./ModalDialog.vue";
import TeamFileLists from "./TeamFileLists.vue";
import { cancelTeamFile, confirmTeamFile, utcTime } from "../store";
import type { TeamFile } from "../store";
import type { LoadCounts } from "../types";

/** What opening a reference file, a customer package, or a decisions file would do, before anything changes. */
const props = defineProps<{ file: TeamFile }>();

const transfer = computed(() => (props.file.kind === "transfer" ? props.file.preview : null));
const decisions = computed(() => (props.file.kind === "decisions" ? props.file.preview : null));

const plural = (count: number, one: string, several: string) => `${count.toLocaleString()} ${count === 1 ? one : several}`;
const fileName = computed(() => props.file.path.split(/[\\/]/).pop() ?? props.file.path);

const title = computed(() => {
  if (decisions.value) return `Open the decisions of ${decisions.value.customer}`;
  if (transfer.value?.kind === "matchduckCustomer") return `Open the package of ${transfer.value.customer ?? "a customer"}`;
  return "Open the reference file";
});

/** Decisions and assessments together. */
const loadCounts = computed(() => {
  const report = decisions.value;
  if (!report) return null;
  const sum = (key: keyof LoadCounts) => report.decisions[key] + report.assessments[key];
  return { new: sum("new"), same: sum("same"), conflicts: sum("conflicts"), skipped: sum("skipped") };
});

const replaced = computed(() => {
  const now = transfer.value?.replacesReference;
  return now && (now.sources.length || now.assessments) ? now : null;
});
</script>

<template>
  <ModalDialog :title="title" @close="cancelTeamFile">
    <p class="mono muted file">{{ fileName }}</p>

    <template v-if="transfer">
      <p class="muted">Made {{ utcTime(transfer.createdAt) }} with matchduck {{ transfer.appVersion }}.</p>

      <template v-if="transfer.kind === 'matchduckReference'">
        <p>
          It brings {{ plural(transfer.sources.length, "source", "sources") }}<template v-if="transfer.sources.length">:
            <strong>{{ transfer.sources.join(", ") }}</strong></template>.
        </p>
        <p v-if="replaced" class="warn">
          It replaces the reference that you have now: {{ plural(replaced.sources.length, "source", "sources")
          }}<template v-if="replaced.sources.length"> ({{ replaced.sources.join(", ") }})</template> and
          {{ plural(replaced.assessments, "settled difference", "settled differences") }}. matchduck keeps a backup of it.
        </p>
        <p v-else class="muted">You have no reference yet.</p>
      </template>

      <template v-else>
        <p v-if="transfer.counts">
          {{ plural(transfer.counts.theaters, "theater", "theaters") }}: {{ transfer.counts.hasNumber.toLocaleString() }}
          have a number, {{ transfer.counts.auto.toLocaleString() }} filled automatically,
          {{ transfer.counts.review.toLocaleString() }} to review, {{ transfer.counts.none.toLocaleString() }} without a
          match.
        </p>
        <p>
          {{
            transfer.decisionsInFile
              ? `It brings ${plural(transfer.decisionsInFile, "decision or assessment", "decisions and assessments")}.`
              : "It brings no decisions."
          }}
        </p>
        <p v-if="transfer.decisionsHere">
          {{ transfer.customer }} is here already, with
          {{ plural(transfer.decisionsHere, "decision or assessment", "decisions and assessments") }}. They are kept: the
          package adds its own only for theaters that you haven't decided.
        </p>
        <p class="muted">Opening runs the fill for {{ transfer.customer }}.</p>
      </template>

      <ul class="files">
        <li v-for="table in transfer.tables" :key="table.name">
          <span class="table mono">{{ table.name }}</span>
          <span class="muted">{{ plural(table.rows, "row", "rows") }}</span>
          <span v-if="table.replaces" class="tag warn">replaces the table here</span>
        </li>
      </ul>

      <TeamFileLists :warnings="transfer.warnings" :skipped="[]" skipped-title="" />
    </template>

    <template v-else-if="decisions && loadCounts">
      <p class="muted">Saved {{ utcTime(decisions.savedAt) }}.</p>
      <div class="counts">
        <div class="count">
          <span class="count-value">{{ loadCounts.new.toLocaleString() }}</span>
          <span class="muted">new</span>
        </div>
        <div class="count">
          <span class="count-value">{{ loadCounts.same.toLocaleString() }}</span>
          <span class="muted">the same as here</span>
        </div>
        <div class="count">
          <span class="count-value" :class="{ warn: loadCounts.conflicts }">{{ loadCounts.conflicts.toLocaleString() }}</span>
          <span class="muted">decided otherwise here</span>
        </div>
        <div class="count">
          <span class="count-value" :class="{ warn: loadCounts.skipped }">{{ loadCounts.skipped.toLocaleString() }}</span>
          <span class="muted">skipped</span>
        </div>
      </div>
      <p class="muted note">
        The file has {{ plural(decisions.decisions.inFile, "decision", "decisions") }} and
        {{ plural(decisions.assessments.inFile, "assessment", "assessments") }}.
        <template v-if="loadCounts.conflicts">
          Where you decided a theater otherwise, choose whose decision counts: the file's, or yours.
        </template>
      </p>
      <p :class="{ warn: decisions.resultDifferences.length }">
        <template v-if="decisions.resultDifferences.length">
          When the file wins, the script would set
          {{ plural(decisions.resultDifferences.length, "number", "numbers") }} otherwise than the file says.
        </template>
        <template v-else>When the file wins, the script sets the same numbers as the file.</template>
      </p>

      <TeamFileLists
        :warnings="decisions.warnings"
        :skipped="decisions.skipped"
        skipped-title="Would be skipped"
        :differences="decisions.resultDifferences"
        differences-title="Numbers that would differ"
      />
    </template>

    <p v-if="file.error" class="error">{{ file.error }}</p>

    <template #footer>
      <button class="pill" :disabled="file.busy" @click="cancelTeamFile">Cancel</button>
      <button v-if="transfer?.kind === 'matchduckReference'" class="pill active" :disabled="file.busy" @click="confirmTeamFile()">
        Replace the reference
      </button>
      <button v-else-if="transfer" class="pill active" :disabled="file.busy" @click="confirmTeamFile()">Open</button>
      <template v-else-if="loadCounts?.conflicts">
        <button class="pill" :disabled="file.busy" @click="confirmTeamFile('keepMine')">Load, keep mine</button>
        <button class="pill active" :disabled="file.busy" @click="confirmTeamFile('fileWins')">Load, the file wins</button>
      </template>
      <button v-else class="pill active" :disabled="file.busy" @click="confirmTeamFile('fileWins')">Load</button>
    </template>
  </ModalDialog>
</template>

<style scoped>
p {
  margin: 0 0 var(--space-xs);
}

.file {
  overflow-wrap: anywhere;
}

.warn {
  color: var(--warn);
}

.note {
  margin-top: var(--space-xs);
  font-size: var(--text-caption);
}

.counts {
  margin: var(--space-xs) 0 0;
}

.files {
  display: grid;
  gap: var(--space-xxs);
  max-height: 200px;
  margin: var(--space-sm) 0 0;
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

.table {
  font-weight: 500;
  overflow-wrap: anywhere;
}

.tag.warn {
  flex: none;
  background: var(--warn-band);
  color: var(--warn);
}

.error {
  margin-top: var(--space-sm);
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
