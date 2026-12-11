<script setup lang="ts">
import { computed, ref } from "vue";
import { Check, ChevronRight, Info, Undo2 } from "lucide-vue-next";
import CopyHandle from "./CopyHandle.vue";
import { assessFill, confirmFill, openFillDetails, state } from "../store";
import { differs } from "../textDiffers";
import type { AssessmentVerdict, FillRow } from "../types";

/**
 * One theater whose own number disagrees with the reference: the customer's record next to the reference's,
 * each a card, with what differs marked; the written reason is folded away.
 */
const props = defineProps<{ row: FillRow; customer: string }>();

const verdicts: { verdict: AssessmentVerdict; label: string }[] = [
  { verdict: "theaterRight", label: "Customer right" },
  { verdict: "referenceRight", label: "Reference right" },
  { verdict: "unclear", label: "Unclear" },
];

const busy = ref(false);
const error = ref<string | null>(null);
const open = ref(false);

/** The reference cinema that looks like the same one but has another number (as in matchduck_fill_conflicts). */
const sameCinema = computed(() =>
  props.row.candidates.find((candidate) => candidate.verdict === "same" && candidate.ffaNr !== props.row.currentFfa) ?? null,
);
const kind = computed(() => {
  if (props.row.currentFfa === null) return { label: "Not a number", text: "The customer's FFA number isn't a number." };
  if (sameCinema.value) return { label: "Other number", text: "The reference has another number for this cinema." };
  return { label: "Number taken", text: "The reference has the customer's number only for other cinemas." };
});

const assessmentOpen = computed(() => props.row.assessment?.by === "assistant" && !props.row.assessment.confirmed);
const assessedBy = computed(() => {
  const assessment = props.row.assessment;
  if (!assessment) return null;
  if (assessment.by === "person") return "person";
  return assessment.confirmed ? "AI, confirmed" : "AI";
});

const town = (postalCode: string, city: string) => [postalCode, city].filter(Boolean).join(" ");

async function run(work: () => Promise<string | null>) {
  busy.value = true;
  error.value = await work();
  busy.value = false;
}
const assess = (verdict: AssessmentVerdict | null) => run(() => assessFill(props.row.theaterId, verdict));
const confirm = () => run(() => confirmFill([props.row.theaterId]));
</script>

<template>
  <li class="item-card" :class="{ current: state.fill.details?.theaterId === row.theaterId }">
    <div class="item-head">
      <span class="strong">{{ row.name || "no name" }}</span>
      <span class="mono muted">ID {{ row.theaterId }}</span>
      <span class="kind" :title="kind.text">{{ kind.label }}</span>
    </div>

    <div class="sides">
      <div class="side own" :class="{ right: row.assessment?.verdict === 'theaterRight' }">
        <div class="side-head">
          <span class="side-source">{{ customer }}</span>
          <span class="muted">customer</span>
          <span class="spacer" />
          <span v-if="row.currentFfa !== null" class="mono side-ffa">{{ row.currentFfa }}</span>
          <span v-else class="mark">not a number</span>
        </div>
        <div>{{ row.name || "no name" }}</div>
        <div class="muted">{{ [row.street, town(row.postalCode, row.city)].filter(Boolean).join(", ") || "no address" }}</div>
      </div>

      <div v-if="sameCinema" class="side" :class="{ right: row.assessment?.verdict === 'referenceRight' }">
        <div class="side-head">
          <span class="side-source">{{ sameCinema.source }}</span>
          <span class="mono muted">ID {{ sameCinema.id }}</span>
          <span class="spacer" />
          <span class="mono side-ffa mark">{{ sameCinema.ffaNr }}</span>
        </div>
        <div><span :class="{ mark: differs(sameCinema.name, row.name) }">{{ sameCinema.name }}</span></div>
        <div class="muted">
          <span :class="{ mark: differs(sameCinema.street, row.street) }">{{ sameCinema.street }}</span>,
          {{ town(sameCinema.postalCode, sameCinema.city) }}
        </div>
        <div class="side-foot">
          <span class="match">same cinema</span>
          <span v-if="sameCinema.numberStatus === 'disputed'" class="warn">number disputed</span>
        </div>
      </div>

      <div v-for="holder in row.referenceHolders" :key="`${holder.source}|${holder.id}`" class="side">
        <div class="side-head">
          <span class="side-source">{{ holder.source }}</span>
          <span class="mono muted">ID {{ holder.id }}</span>
          <span class="spacer" />
          <span class="mono side-ffa muted">{{ holder.ffa }}</span>
        </div>
        <div><span :class="{ mark: differs(holder.name, row.name) }">{{ holder.name }}</span></div>
        <div class="muted">
          <span :class="{ mark: differs(holder.street, row.street) }">{{ holder.street }}</span>,
          <span :class="{ mark: differs(holder.city, row.city) }">{{ town(holder.postalCode, holder.city) }}</span>
        </div>
        <div class="side-foot">
          <span class="match">has the customer's number</span>
        </div>
      </div>
    </div>

    <p v-if="row.assessment?.note" class="item-note">{{ row.assessment.note }}</p>
    <p v-if="open && row.reason" class="reason">{{ row.reason }}</p>

    <div class="item-foot">
      <div class="segmented">
        <button
          v-for="option in verdicts"
          :key="option.verdict"
          :class="{ active: row.assessment?.verdict === option.verdict }"
          :disabled="busy"
          @click="assess(option.verdict)"
        >
          {{ option.label }}
        </button>
      </div>
      <template v-if="row.assessment">
        <button v-if="assessmentOpen" class="pill active" :disabled="busy" @click="confirm"><Check :size="13" /> Confirm</button>
        <button class="icon-button" title="Clear the assessment" :disabled="busy" @click="assess(null)">
          <Undo2 :size="13" />
        </button>
      </template>
      <span class="spacer" />
      <span v-if="row.assessment" class="tag" :class="{ open: assessmentOpen }">{{ assessedBy }}</span>
      <button v-if="row.reason" class="disclose" :aria-expanded="open" @click="open = !open">
        <ChevronRight :size="13" class="chevron" :class="{ open }" />
        Why
      </button>
      <CopyHandle :label="`${customer} ${row.theaterId}`" :text="`matchduck differ item ${customer} ${row.theaterId}`" />
      <button class="pill" title="The customer's and the reference's full rows" @click="openFillDetails(row.theaterId)">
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
  align-items: center;
  gap: var(--space-xs);
}

.strong {
  font-weight: 500;
}

.spacer {
  flex: 1;
}

.kind {
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  background: var(--warn-band);
  color: var(--warn);
  font-size: var(--text-caption);
  font-weight: 500;
}

/* The customer's own record: outlined, so it doesn't read as one more reference row. */
.side.own:not(.right) {
  border-color: var(--hairline-strong);
  background: var(--surface-1);
}

.current .side.own:not(.right) {
  background: var(--surface-2);
}

/* What differs from the customer's record. */
.mark {
  padding: 0 var(--space-xxs);
  margin: 0 calc(-1 * var(--space-xxs));
  border-radius: var(--radius-xs);
  background: var(--warn-band);
}

.side-foot {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-xxs) var(--space-xs);
  margin-top: var(--space-xs);
  font-size: var(--text-caption);
}

.match {
  color: var(--ink-subtle);
}

.warn {
  color: var(--warn);
}

.reason {
  padding: var(--space-xxs) var(--space-sm);
  border-left: 2px solid var(--hairline);
  color: var(--ink-subtle);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

.disclose {
  display: inline-flex;
  align-items: center;
  gap: var(--space-xxs);
  height: var(--control-height);
  padding: 0 var(--space-xs);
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

.error {
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
