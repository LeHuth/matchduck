<script setup lang="ts">
import { computed, reactive, watch } from "vue";
import { ChevronRight } from "lucide-vue-next";
import ModalDialog from "./ModalDialog.vue";
import FillSourceRows from "./FillSourceRows.vue";
import NumberHolders from "./NumberHolders.vue";
import { closeFillDetails, state } from "../store";
import type {
  DetailFact,
  DetailNearMiss,
  DetailOtherTheater,
  FillRow,
  FillStatus,
  FillVerdict,
  ReferenceIssueKind,
} from "../types";

defineProps<{ docked?: boolean }>();

/** Everything known about one theater, for reading before a decision; the decisions stay on the page. */
const details = computed(() => state.fill.details);
const data = computed(() => details.value?.data ?? null);
const title = computed(() => {
  const row = data.value?.row;
  return row ? `Details of ${row.name || "no name"}, ID ${row.theaterId}` : `Details of theater ${details.value?.theaterId ?? ""}`;
});

const verdicts: Record<FillVerdict, string> = {
  same: "same cinema",
  sameAddress: "same address, other name",
  sameName: "same name, other address",
};
const statuses: Record<FillStatus, string> = {
  hasNumber: "has a number",
  differs: "differs from the reference",
  auto: "filled automatically",
  review: "in the review",
  none: "no match",
  closed: "closed, left alone",
};
const relations: Record<DetailOtherTheater["relation"], string> = {
  candidateNumber: "has a candidate's number",
  getsCandidateNumber: "gets a candidate's number",
  same: "same cinema",
  sameAddress: "same address, other name",
};
const factKinds: Record<DetailFact["kind"], string> = {
  hallNumbers: "hall numbers",
  sharedIdentifier: "same record",
  numberElsewhere: "other town",
  sourceNote: "note",
};
const issueKinds: Record<ReferenceIssueKind, string> = {
  invalidNumber: "invalid number",
  unusualNumber: "unusual number",
  numberReused: "used twice in one source",
  numberDisputed: "number disputed",
  cinemaDisputed: "cinema disputed",
};

const town = (postalCode: string, city: string) => [postalCode, city].filter(Boolean).join(" ");
const address = (place: { street: string; postalCode: string; city: string }) =>
  [place.street, town(place.postalCode, place.city)].filter(Boolean).join(", ");
const by = (decided: { by: string; confirmed: boolean }) =>
  decided.by === "person" ? "person" : decided.confirmed ? "AI, confirmed" : "AI";
const decisionText = (row: FillRow) =>
  row.decision?.kind === "accept"
    ? `Accepted ${row.decision.ffaNr}`
    : row.decision?.kind === "suggest"
      ? `Suggests ${row.decision.ffaNr}`
      : "Left without a number";

/** The near misses whose rows are open; all start closed, also for the next theater. */
const openMisses = reactive(new Set<string>());
watch(() => details.value?.theaterId, () => openMisses.clear());
const missKey = (miss: DetailNearMiss) => `${miss.source}|${miss.id}|${miss.ffaNr}`;
function toggleMiss(miss: DetailNearMiss) {
  const key = missKey(miss);
  if (!openMisses.delete(key)) openMisses.add(key);
}
</script>

<template>
  <ModalDialog :title="title" wide :docked="docked" @close="closeFillDetails">
    <p v-if="details?.error" class="error">{{ details.error }}</p>
    <p v-else-if="!data" class="muted">Loading…</p>

    <div v-else class="details">
      <section v-if="data.facts.length">
        <h3>What stands out</h3>
        <ul class="facts">
          <li v-for="(fact, index) in data.facts" :key="index">
            <span class="tag">{{ factKinds[fact.kind] }}</span> {{ fact.text }}
          </li>
        </ul>
      </section>

      <section>
        <h3>Theater</h3>
        <p>
          <span class="strong">{{ statuses[data.row.status] }}</span>
          <template v-if="data.row.currentFfa !== null">, FFA {{ data.row.currentFfa }}</template>
          <template v-if="data.row.proposedFfa !== null">, proposed {{ data.row.proposedFfa }}</template>
        </p>
        <p v-if="data.row.reason" class="muted">{{ data.row.reason }}</p>
        <p v-if="data.row.decision">
          <span class="tag">{{ by(data.row.decision) }}</span> {{ decisionText(data.row) }}
          <span v-if="data.row.decision.note" class="muted">{{ data.row.decision.note }}</span>
        </p>
        <p v-if="data.row.assessment">
          <span class="tag">{{ by(data.row.assessment) }}</span> Assessment: {{ data.row.assessment.verdict }}
          <span v-if="data.row.assessment.note" class="muted">{{ data.row.assessment.note }}</span>
        </p>
        <FillSourceRows :rows="data.theater" />
      </section>

      <section>
        <h3>Candidates</h3>
        <p v-if="!data.candidates.length" class="muted">No candidate.</p>
        <div v-for="(candidate, index) in data.candidates" :key="`${candidate.source}|${candidate.id}|${candidate.ffaNr}`" class="block">
          <p class="block-head">
            <span class="strong">{{ candidate.source }} <span class="mono">{{ candidate.id }}</span></span>
            <span class="mono strong">FFA {{ candidate.ffaNr }}</span>
            <template v-if="data.row.candidates[index]">
              <span>{{ verdicts[data.row.candidates[index].verdict] }}</span>
              <span class="muted">score {{ data.row.candidates[index].score.toFixed(2) }}</span>
              <span v-if="data.row.candidates[index].numberStatus === 'disputed'" class="warn">number disputed</span>
            </template>
          </p>
          <FillSourceRows :rows="candidate.sourceRows" />
        </div>
      </section>

      <section v-if="data.numbers.length">
        <h3>Who else has the number</h3>
        <div v-for="number in data.numbers" :key="`${data.theaterId}|${number.ffaNr}`" class="block">
          <p class="block-head">
            <span class="mono strong">FFA {{ number.ffaNr }}</span>
            <span :class="{ warn: number.status === 'disputed' }">{{ number.status ?? "no longer in the reference" }}</span>
          </p>
          <NumberHolders v-if="number.holders.length" :holders="number.holders" :shown-elsewhere="data.candidates" />
          <ul v-if="number.issues.length" class="issues">
            <li v-for="(issue, issueIndex) in number.issues" :key="issueIndex">
              <span class="tag open">{{ issueKinds[issue.kind] }}</span> {{ issue.detail }}
            </li>
          </ul>
        </div>
      </section>

      <section>
        <h3>Near misses</h3>
        <p class="muted note">Reference cinemas in the same town whose name or street comes close, but that didn't match.</p>
        <p v-if="!data.nearMisses.length" class="muted">None.</p>
        <div v-else class="scroll">
          <table class="list">
            <thead>
              <tr>
                <th class="number">FFA</th><th>Source</th><th>Name</th><th>Address</th><th class="number">Name, street</th><th />
              </tr>
            </thead>
            <tbody>
              <template v-for="miss in data.nearMisses" :key="missKey(miss)">
                <tr>
                  <td class="number mono">{{ miss.ffaNr }}</td>
                  <td>{{ miss.source }} <span class="mono muted">{{ miss.id }}</span></td>
                  <td>{{ miss.name }}</td>
                  <td>{{ address(miss) }}</td>
                  <td class="number muted">{{ miss.nameScore.toFixed(2) }}, {{ miss.streetScore.toFixed(2) }}</td>
                  <td class="toggle">
                    <button class="disclose" :aria-expanded="openMisses.has(missKey(miss))" @click="toggleMiss(miss)">
                      <ChevronRight :size="13" class="chevron" :class="{ open: openMisses.has(missKey(miss)) }" /> Rows
                    </button>
                  </td>
                </tr>
                <tr v-if="openMisses.has(missKey(miss))" class="rows">
                  <td colspan="6">
                    <p v-if="!miss.rows.length" class="muted">The source's tables have no row with this ID any more.</p>
                    <FillSourceRows v-for="(rows, index) in miss.rows" :key="index" :rows="rows" />
                  </td>
                </tr>
              </template>
            </tbody>
          </table>
        </div>
      </section>

      <section>
        <h3>Other theaters of {{ data.customer }}</h3>
        <p v-if="!data.otherTheaters.length" class="muted">None has a candidate's number or the same address.</p>
        <div v-else class="scroll">
          <table class="list">
            <thead>
              <tr><th>Theater</th><th>Address</th><th class="number">FFA</th><th>Status</th><th>Why</th></tr>
            </thead>
            <tbody>
              <tr v-for="other in data.otherTheaters" :key="other.theaterId">
                <td>{{ other.name || "no name" }} <span class="mono muted">ID {{ other.theaterId }}</span></td>
                <td>{{ address(other) }}</td>
                <td class="number mono">
                  {{ other.currentFfa ?? "" }}<span v-if="other.currentFfa === null && other.getsFfa !== null" class="muted">
                    → {{ other.getsFfa }}</span>
                </td>
                <td>{{ statuses[other.status] }}</td>
                <td>{{ relations[other.relation] }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </section>
    </div>

    <template #footer>
      <button class="pill" @click="closeFillDetails">Close</button>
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

.list .toggle {
  width: 1%;
  white-space: nowrap;
}

.list tr.rows td {
  padding: var(--space-xs) var(--space-xs) var(--space-sm) var(--space-md);
  border-left: 2px solid var(--hairline);
}

.disclose {
  display: inline-flex;
  align-items: center;
  gap: var(--space-xxs);
  padding: var(--space-xxs) var(--space-xs);
  border: 0;
  border-radius: var(--radius-md);
  background: transparent;
  color: var(--ink-subtle);
  font-size: var(--text-caption);
}

.disclose:hover {
  background: var(--surface-3);
  color: var(--ink);
}

.chevron {
  transition: transform 0.12s ease;
}

.chevron.open {
  transform: rotate(90deg);
}

.facts {
  display: grid;
  gap: var(--space-xxs);
  margin: 0;
  padding: 0;
  list-style: none;
}

.facts li {
  overflow-wrap: anywhere;
}

.issues {
  margin: var(--space-xs) 0 0;
  padding: 0;
  list-style: none;
  font-size: var(--text-caption);
}

.issues li {
  overflow-wrap: anywhere;
}

.issues li + li {
  margin-top: var(--space-xxs);
}
</style>
