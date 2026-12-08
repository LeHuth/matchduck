<script setup lang="ts">
import { computed, ref } from "vue";
import { Check, Info, Undo2 } from "lucide-vue-next";
import FillNumberField from "./FillNumberField.vue";
import { confirmFill, decideFill, openFillDetails, state } from "../store";
import type { FillCandidate, FillDecision, FillRow, FillVerdict } from "../types";

/** One theater in the review: its record above its candidates, field by field, with the decision. */
const props = defineProps<{ row: FillRow; customer: string }>();

const verdicts: Record<FillVerdict, string> = {
  same: "same cinema",
  sameAddress: "same address, other name",
  sameName: "same name, other address",
};

/** The number waiting for a second click because another theater has it. */
const confirming = ref<number | null>(null);
const busy = ref(false);
const error = ref<string | null>(null);

const accepted = computed(() => (props.row.decision?.kind === "accept" ? props.row.decision.ffaNr : null));
/** The assistant's decision that no person confirmed; deciding the row yourself replaces it. */
const assistantOpen = computed(() => props.row.decision?.by === "assistant" && !props.row.decision.confirmed);
const decidable = computed(() => !props.row.decision || assistantOpen.value);
const decidedBy = computed(() => {
  const decision = props.row.decision;
  if (!decision) return null;
  if (decision.by === "person") return "person";
  return decision.confirmed ? "assistant, confirmed" : "assistant";
});
function inUseWarning(ffaNr: number) {
  const ids = props.row.numberHolders;
  if (ids.length === 0) return `Another theater of ${props.customer} already has ${ffaNr}.`;
  return ids.length > 1 ? `Theaters ${ids.join(", ")} already have ${ffaNr}.` : `Theater ${ids[0]} already has ${ffaNr}.`;
}
const inUse = (ffaNr: number) => props.row.numberInUse && ffaNr === props.row.proposedFfa;
const town = (postalCode: string, city: string) => [postalCode, city].filter(Boolean).join(" ");
const candidateKey = (candidate: FillCandidate) => `${candidate.source}|${candidate.id}|${candidate.ffaNr}`;

async function decide(decision: FillDecision | { kind: "clear" }) {
  busy.value = true;
  confirming.value = null;
  error.value = await decideFill(props.row.theaterId, decision);
  busy.value = false;
}

async function confirm() {
  busy.value = true;
  error.value = await confirmFill([props.row.theaterId]);
  busy.value = false;
}

function accept(ffaNr: number) {
  if (inUse(ffaNr) && confirming.value !== ffaNr) confirming.value = ffaNr;
  else void decide({ kind: "accept", ffaNr });
}
</script>

<template>
  <li class="review-item" :class="{ decided: row.decision, current: state.fill.details?.theaterId === row.theaterId }">
    <div class="item-head">
      <span class="strong">{{ row.name || "no name" }}</span>
      <span class="mono muted">ID {{ row.theaterId }}</span>
      <button class="pill" title="The theater's and the candidates' full rows" @click="openFillDetails(row.theaterId)">
        <Info :size="13" /> Details
      </button>
      <span class="spacer" />
      <template v-if="row.decision">
        <span class="tag" :class="{ open: assistantOpen }">{{ decidedBy }}</span>
        <span class="decision">{{ accepted !== null ? `Accepted ${accepted}` : "Left without a number" }}</span>
        <button v-if="assistantOpen" class="pill" :disabled="busy" @click="confirm"><Check :size="13" /> Confirm</button>
        <button class="pill" :disabled="busy" @click="decide({ kind: 'clear' })"><Undo2 :size="13" /> Undo</button>
      </template>
    </div>
    <p v-if="row.decision?.note" class="assistant-note">{{ row.decision.note }}</p>
    <p v-if="row.reason" class="reason muted">{{ row.reason }}</p>

    <table class="compare">
      <thead>
        <tr>
          <th class="col-who" />
          <th class="col-ffa number">FFA</th>
          <th>Name</th>
          <th>Street</th>
          <th class="col-town town">Town</th>
          <th class="col-match">Match</th>
          <th class="col-action" />
        </tr>
      </thead>
      <tbody>
        <tr class="own">
          <td class="who">{{ customer }}</td>
          <td class="number mono muted">{{ accepted ?? "none" }}</td>
          <td>{{ row.name }}</td>
          <td>
            {{ row.street }}<span class="inline-town">{{ town(row.postalCode, row.city) }}</span>
          </td>
          <td class="town">{{ town(row.postalCode, row.city) }}</td>
          <td />
          <td />
        </tr>
        <tr v-for="candidate in row.candidates" :key="candidateKey(candidate)" :class="{ chosen: accepted === candidate.ffaNr }">
          <td class="who">
            {{ candidate.source }}
            <span class="mono muted source-id">{{ candidate.id }}</span>
          </td>
          <td class="number mono ffa">{{ candidate.ffaNr }}</td>
          <td><span :class="{ differs: candidate.verdict === 'sameAddress' }">{{ candidate.name }}</span></td>
          <td>
            <span :class="{ differs: candidate.verdict === 'sameName' }">{{ candidate.street }}</span>
            <span class="inline-town">{{ town(candidate.postalCode, candidate.city) }}</span>
          </td>
          <td class="town">{{ town(candidate.postalCode, candidate.city) }}</td>
          <td class="match">
            <span :title="`Score ${candidate.score.toFixed(2)}`">{{ verdicts[candidate.verdict] }}</span>
            <span v-if="candidate.numberStatus === 'disputed'" class="warn">number disputed</span>
            <span v-if="inUse(candidate.ffaNr)" class="warn">number in use</span>
          </td>
          <td class="action">
            <button
              v-if="decidable && accepted !== candidate.ffaNr"
              class="pill"
              :disabled="busy || confirming === candidate.ffaNr"
              :title="inUse(candidate.ffaNr) ? inUseWarning(candidate.ffaNr) : undefined"
              @click="accept(candidate.ffaNr)"
            >
              Accept
            </button>
          </td>
        </tr>
      </tbody>
    </table>

    <div v-if="confirming !== null" class="confirm">
      <span class="warn">{{ inUseWarning(confirming) }} Give it to this theater as well?</span>
      <span class="spacer" />
      <button class="pill active" :disabled="busy" @click="decide({ kind: 'accept', ffaNr: confirming })">Accept anyway</button>
      <button class="pill" @click="confirming = null">Cancel</button>
    </div>

    <div v-if="decidable" class="item-foot">
      <FillNumberField :disabled="busy" @accept="accept" />
      <button v-if="!row.decision || accepted !== null" class="pill" :disabled="busy" @click="decide({ kind: 'reject' })">
        No number
      </button>
    </div>
    <p v-if="error" class="error">{{ error }}</p>
  </li>
</template>

<style scoped>
.review-item {
  display: grid;
  gap: 6px;
  padding: 12px 0;
  border-bottom: 1px solid var(--border);
}

.review-item:last-child {
  border-bottom: 0;
}

.review-item.current {
  background: var(--band);
}

.item-head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  min-height: 28px;
}

.spacer {
  flex: 1;
}

.strong {
  font-weight: 500;
}

.decision {
  font-weight: 500;
}

.assistant-note {
  padding: 4px 10px;
  border-left: 2px solid var(--border);
  overflow-wrap: anywhere;
}

p {
  margin: 0;
}

.reason {
  font-size: 12px;
  overflow-wrap: anywhere;
}

.compare {
  width: 100%;
  border-collapse: collapse;
  table-layout: fixed;
}

.col-who {
  width: 112px;
}

.col-ffa {
  width: 66px;
}

.col-town {
  width: 22%;
}

.col-match {
  width: 150px;
}

.col-action {
  width: 84px;
}

.inline-town {
  display: none;
}

.compare th,
.compare td {
  padding: 4px 8px;
  text-align: left;
  vertical-align: top;
}

.compare th {
  color: var(--text-3);
  font-size: 11.5px;
  font-weight: 500;
}

.compare td {
  border-top: 1px solid var(--border);
  overflow-wrap: anywhere;
}

.compare tr.own td {
  background: var(--band);
  border-top: 0;
}

.compare tr.chosen td {
  background: var(--selected);
}

.compare .number {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.who {
  font-weight: 500;
  overflow-wrap: anywhere;
}

/* On its own line, so a long source name can't push the ID into the FFA column. */
.source-id {
  display: block;
  font-size: 12px;
  font-weight: 400;
}

.ffa {
  font-weight: 500;
}

.differs {
  padding: 0 3px;
  margin: 0 -3px;
  border-radius: 3px;
  background: var(--warn-band);
}

.match span {
  display: block;
  font-size: 12px;
}

.action {
  text-align: right;
}

.warn {
  color: var(--warn);
}

.confirm {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-radius: var(--radius);
  background: var(--warn-band);
}

.item-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

/* Beside the 244 px sidebar, the town moves under the street. */
@media (max-width: 1080px) {
  .compare .town {
    display: none;
  }

  .inline-town {
    display: block;
    color: var(--text-2);
  }

  .col-match {
    width: 120px;
  }
}

.error {
  color: var(--bad);
  font-size: 12px;
  overflow-wrap: anywhere;
}
</style>
