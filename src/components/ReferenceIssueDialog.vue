<script setup lang="ts">
import { computed } from "vue";
import ModalDialog from "./ModalDialog.vue";
import FillSourceRows from "./FillSourceRows.vue";
import { closeReferenceDetails, state } from "../store";
import type { IssueSide, ReferenceIssueDetails, ReferenceIssueKind } from "../types";

/** Everything known about one difference, for reading before a verdict; the verdict stays on the page. */
const details = computed(() => state.referenceDetails);
const data = computed(() => details.value?.data ?? null);

const issueKinds: Record<ReferenceIssueKind, string> = {
  invalidNumber: "invalid number",
  unusualNumber: "unusual number",
  numberReused: "used twice in one source",
  numberDisputed: "number disputed",
  cinemaDisputed: "cinema disputed",
};
const relations: Record<ReferenceIssueDetails["related"][number]["relation"], string> = {
  same: "same cinema",
  sameAddress: "same address, other name",
  sameName: "same name, other address",
};

const title = computed(() => {
  const issue = data.value?.issue;
  if (!issue) return "Details of the difference";
  return issue.b ? `${issue.a.source} ${issue.a.ffa} and ${issue.b.source} ${issue.b.ffa}` : `${issue.a.source} ${issue.a.ffa}`;
});
const sides = computed(() => {
  const found = data.value;
  if (!found) return [];
  const list: { letter: "a" | "b"; side: IssueSide; rows: ReferenceIssueDetails["a"] }[] = [
    { letter: "a", side: found.issue.a, rows: found.a },
  ];
  if (found.issue.b) list.push({ letter: "b", side: found.issue.b, rows: found.b });
  return list;
});
const address = (place: IssueSide) =>
  [place.street, [place.postalCode, place.city].filter(Boolean).join(" ")].filter(Boolean).join(", ");
const label = (side: IssueSide) => `${side.source} ${side.id}`;
const sideOf = (letter: "a" | "b") => (letter === "a" ? data.value?.issue.a : data.value?.issue.b) ?? null;
</script>

<template>
  <ModalDialog :title="title" wide @close="closeReferenceDetails">
    <p v-if="details?.error" class="error">{{ details.error }}</p>
    <p v-else-if="!data" class="muted">Loading…</p>

    <div v-else class="details">
      <p class="muted">{{ data.issue.detail }}</p>

      <section v-for="entry in sides" :key="entry.letter">
        <h3>
          {{ label(entry.side) }} <span class="mono">FFA {{ entry.side.ffa }}</span>
          <span class="muted plain">{{ entry.side.name }}, {{ address(entry.side) }}</span>
        </h3>
        <p v-if="!entry.rows.length" class="muted">The source's tables have no row with this ID any more.</p>
        <FillSourceRows v-for="(rows, index) in entry.rows" :key="index" :rows="rows" />
      </section>

      <section v-if="data.numbers.length">
        <h3>Who has the numbers</h3>
        <div v-for="number in data.numbers" :key="number.ffaNr" class="block">
          <p class="block-head">
            <span class="mono strong">FFA {{ number.ffaNr }}</span>
            <span :class="{ warn: number.status === 'disputed' }">{{ number.status ?? "no longer in the reference" }}</span>
          </p>
          <div class="scroll">
            <table v-if="number.holders.length" class="list">
              <thead>
                <tr><th>Source</th><th>Name</th><th>Address</th></tr>
              </thead>
              <tbody>
                <tr v-for="holder in number.holders" :key="`${holder.source}|${holder.id}`">
                  <td>{{ holder.source }} <span class="mono muted">{{ holder.id }}</span></td>
                  <td>{{ holder.name }}</td>
                  <td>{{ address(holder) }}</td>
                </tr>
              </tbody>
            </table>
          </div>
          <ul v-if="number.issues.length" class="issues">
            <li v-for="(issue, index) in number.issues" :key="index">
              <span class="tag open">{{ issueKinds[issue.kind] }}</span> {{ issue.detail }}
            </li>
          </ul>
        </div>
      </section>

      <section>
        <h3>The same cinemas under another number</h3>
        <p class="muted note">Rows of the reference that look like the cinema of a side but have another number.</p>
        <p v-if="!data.related.length" class="muted">None.</p>
        <div v-else class="scroll">
          <table class="list">
            <thead>
              <tr><th>Looks like</th><th class="number">FFA</th><th>Source</th><th>Name</th><th>Address</th><th>How</th></tr>
            </thead>
            <tbody>
              <tr v-for="cinema in data.related" :key="`${cinema.side}|${cinema.source}|${cinema.id}|${cinema.ffa}`">
                <td>{{ sideOf(cinema.side) ? label(sideOf(cinema.side)!) : cinema.side }}</td>
                <td class="number mono">{{ cinema.ffa }}</td>
                <td>{{ cinema.source }} <span class="mono muted">{{ cinema.id }}</span></td>
                <td>{{ cinema.name }}</td>
                <td>{{ address(cinema) }}</td>
                <td>{{ relations[cinema.relation] }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </div>

    <template #footer>
      <button class="pill" @click="closeReferenceDetails">Close</button>
    </template>
  </ModalDialog>
</template>

<style scoped>
p {
  margin: 0 0 var(--space-xs);
  overflow-wrap: anywhere;
}

.details {
  display: grid;
  gap: var(--space-md);
  min-width: 0;
}

section {
  min-width: 0;
}

h3 {
  margin: 0 0 var(--space-xs);
  font-size: var(--text-body-sm);
  font-weight: 500;
}

.plain {
  margin-left: var(--space-xs);
  font-weight: 400;
}

.strong {
  font-weight: 500;
}

.note {
  font-size: var(--text-caption);
}

.warn {
  color: var(--warn);
}

.error {
  color: var(--bad);
  font-size: var(--text-caption);
}

.block {
  padding: var(--space-xs) 0;
  border-top: 1px solid var(--hairline);
}

.block-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-xxs) var(--space-sm);
}

.scroll {
  overflow-x: auto;
}

.list {
  width: 100%;
  border-collapse: collapse;
}

.list th,
.list td {
  padding: var(--space-xxs) var(--space-xs);
  border-bottom: 1px solid var(--hairline);
  text-align: left;
  vertical-align: top;
  overflow-wrap: anywhere;
}

.list th {
  color: var(--ink-subtle);
  font-size: var(--text-caption);
  font-weight: 500;
}

.list tbody tr:last-child td {
  border-bottom: 0;
}

.list .number {
  text-align: right;
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.issues {
  margin: var(--space-xs) 0 0;
  padding: 0;
  list-style: none;
  font-size: var(--text-caption);
}

.issues li + li {
  margin-top: var(--space-xxs);
}
</style>
