<script setup lang="ts">
import { computed, ref } from "vue";
import { Bot, Check, Info, Undo2 } from "lucide-vue-next";
import CopyHandle from "./CopyHandle.vue";
import FillNumberField from "./FillNumberField.vue";
import { confirmFill, decideFill, openFillDetails, state } from "../store";
import type { FillCandidate, FillDecision, FillRow, FillVerdict } from "../types";

/** One theater in the review: its record next to its candidates, each a card, with the decision. */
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
/** The assistant's suggestion: a number it may not accept, waiting for a person's Accept. */
const suggested = computed(() => (props.row.decision?.kind === "suggest" ? props.row.decision.ffaNr : null));
/** The assistant's decision that no person confirmed; deciding the row yourself replaces it. */
const assistantOpen = computed(() => props.row.decision?.by === "assistant" && !props.row.decision.confirmed);
const decidable = computed(() => !props.row.decision || assistantOpen.value);
/** Who decided what, in words: "AI suggests 1361", "Accepted 1361". */
const decisionHeadline = computed(() => {
  const decision = props.row.decision;
  if (!decision) return "";
  const byAssistant = decision.by === "assistant";
  if (decision.kind === "suggest") return `AI suggests ${decision.ffaNr}`;
  if (decision.kind === "accept") return byAssistant ? `AI accepted ${decision.ffaNr}` : `Accepted ${decision.ffaNr}`;
  return byAssistant ? "AI left it without a number" : "Left without a number";
});
const decisionStatus = computed(() => {
  const decision = props.row.decision;
  if (!decision) return "";
  if (decision.by === "person") return "by a person";
  return decision.confirmed ? "confirmed by a person" : "waiting for you";
});
function inUseWarning(ffaNr: number) {
  const ids = props.row.numberHolders;
  if (ids.length === 0) return `Another theater of ${props.customer} already has ${ffaNr}.`;
  return ids.length > 1 ? `Theaters ${ids.join(", ")} already have ${ffaNr}.` : `Theater ${ids[0]} already has ${ffaNr}.`;
}
const inUse = (ffaNr: number) => props.row.numberInUse && ffaNr === props.row.proposedFfa;
const place = (record: { street: string; postalCode: string; city: string }) =>
  [record.street, [record.postalCode, record.city].filter(Boolean).join(" ")].filter(Boolean).join(", ");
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
  <li class="item-card" :class="{ current: state.fill.details?.theaterId === row.theaterId }">
    <div class="item-head">
      <span class="strong">{{ row.name || "no name" }}</span>
      <span class="mono muted">ID {{ row.theaterId }}</span>
    </div>
    <p v-if="row.reason" class="reason muted">{{ row.reason }}</p>

    <div class="sides">
      <div class="side own">
        <div class="side-head">
          <span class="side-source">{{ customer }}</span>
          <span class="spacer" />
          <span class="mono side-ffa" :class="{ muted: accepted === null }">{{ accepted ?? "none" }}</span>
        </div>
        <div>{{ row.name || "no name" }}</div>
        <div class="muted">{{ place(row) || "no address" }}</div>
      </div>
      <div
        v-for="candidate in row.candidates"
        :key="candidateKey(candidate)"
        class="side"
        :class="{ right: accepted === candidate.ffaNr || suggested === candidate.ffaNr }"
      >
        <div class="side-head">
          <span class="side-source">{{ candidate.source }}</span>
          <span class="mono muted">ID {{ candidate.id }}</span>
          <span class="spacer" />
          <span class="mono side-ffa">{{ candidate.ffaNr }}</span>
        </div>
        <div><span :class="{ differs: candidate.verdict === 'sameAddress' }">{{ candidate.name || "no name" }}</span></div>
        <div class="muted">
          <span :class="{ differs: candidate.verdict === 'sameName' }">{{ place(candidate) || "no address" }}</span>
        </div>
        <div class="side-foot">
          <span class="match" :title="`Score ${candidate.score.toFixed(2)}`">{{ verdicts[candidate.verdict] }}</span>
          <span v-if="candidate.numberStatus === 'disputed'" class="warn">number disputed</span>
          <span v-if="inUse(candidate.ffaNr)" class="warn">number in use</span>
          <span v-if="suggested === candidate.ffaNr" class="suggestion"><Bot :size="13" /> AI suggests this one</span>
          <span class="spacer" />
          <button
            v-if="decidable && accepted !== candidate.ffaNr"
            class="pill"
            :disabled="busy || confirming === candidate.ffaNr"
            :title="inUse(candidate.ffaNr) ? inUseWarning(candidate.ffaNr) : undefined"
            @click="accept(candidate.ffaNr)"
          >
            Accept
          </button>
        </div>
      </div>
    </div>

    <p v-if="row.decision?.note" class="item-note">{{ row.decision.note }}</p>

    <div v-if="confirming !== null" class="confirm">
      <span class="warn">{{ inUseWarning(confirming) }} Give it to this theater as well?</span>
      <span class="spacer" />
      <button class="pill active" :disabled="busy" @click="decide({ kind: 'accept', ffaNr: confirming })">Accept anyway</button>
      <button class="pill" @click="confirming = null">Cancel</button>
    </div>

    <div class="item-foot">
      <template v-if="decidable">
        <FillNumberField :disabled="busy" @accept="accept" />
        <button v-if="row.decision?.kind !== 'reject'" class="pill" :disabled="busy" @click="decide({ kind: 'reject' })">
          No number
        </button>
      </template>
      <template v-if="row.decision">
        <Bot v-if="row.decision.by === 'assistant'" :size="15" class="decision-icon" />
        <span class="decision">{{ decisionHeadline }}</span>
        <span class="muted">{{ decisionStatus }}</span>
        <button v-if="assistantOpen && suggested === null" class="pill active" :disabled="busy" @click="confirm">
          <Check :size="13" /> Confirm
        </button>
        <button
          v-if="suggested === null"
          class="icon-button"
          title="Undo the decision; the theater is open again"
          :disabled="busy"
          @click="decide({ kind: 'clear' })"
        >
          <Undo2 :size="13" />
        </button>
      </template>
      <span class="spacer" />
      <CopyHandle :label="`${customer} ${row.theaterId}`" :text="`matchduck review item ${customer} ${row.theaterId}`" />
      <button class="pill" title="The theater's and the candidates' full rows" @click="openFillDetails(row.theaterId)">
        <Info :size="13" /> Details
      </button>
    </div>
    <p v-if="error" class="error">{{ error }}</p>
  </li>
</template>

<style scoped>
/* Card, sides, note, and foot: the .item-card classes in styles.css. */
.item-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-xs);
}

.strong,
.decision {
  font-weight: 500;
}

.spacer {
  flex: 1;
}

.reason {
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

/* The customer's own record: outlined, so it doesn't read as one more candidate. */
.side.own {
  border-color: var(--hairline-strong);
  background: var(--surface-1);
}

.current .side.own {
  background: var(--surface-2);
}

/* What differs from the theater's record. */
.differs {
  padding: 0 var(--space-xxs);
  margin: 0 calc(-1 * var(--space-xxs));
  border-radius: var(--radius-xs);
  background: var(--warn-band);
}

.side-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-xxs) var(--space-xs);
  margin-top: var(--space-xs);
  font-size: var(--text-caption);
}

.match {
  color: var(--ink-subtle);
}

.suggestion {
  display: inline-flex;
  align-items: center;
  gap: var(--space-xxs);
  color: var(--ink);
  font-weight: 500;
}

.decision-icon {
  color: var(--ink-subtle);
}

.warn {
  color: var(--warn);
}

.confirm {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-xs);
  padding: var(--space-xs) var(--space-sm);
  border-radius: var(--radius-md);
  background: var(--warn-band);
}

.error {
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
