<script setup lang="ts">
import { computed, ref } from "vue";
import { Check, ChevronRight, Info, Undo2 } from "lucide-vue-next";
import { assessFill, confirmFill, openFillDetails, state } from "../store";
import type { AssessmentVerdict, FillRow } from "../types";

/**
 * One theater whose own number disagrees with the reference: the customer's record above the reference's,
 * field by field, so the difference shows at a glance; the written reason is folded away.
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
  return assessment.confirmed ? "assistant, confirmed" : "assistant";
});

const town = (postalCode: string, city: string) => [postalCode, city].filter(Boolean).join(" ");
/** Close enough to count as the same text: case, punctuation, and Straße/Str. ignored. */
const normalize = (value: string) =>
  value
    .toLowerCase()
    .replace(/stra(ss|ß)e/g, "str")
    .replace(/[^\p{L}\p{N}]/gu, "");
const differs = (theirs: string, ours: string) => Boolean(theirs) && normalize(theirs) !== normalize(ours);

async function run(work: () => Promise<string | null>) {
  busy.value = true;
  error.value = await work();
  busy.value = false;
}
const assess = (verdict: AssessmentVerdict | null) => run(() => assessFill(props.row.theaterId, verdict));
const confirm = () => run(() => confirmFill([props.row.theaterId]));
</script>

<template>
  <li class="differ-item" :class="{ assessed: row.assessment, current: state.fill.details?.theaterId === row.theaterId }">
    <div class="item-head">
      <span class="strong">{{ row.name || "no name" }}</span>
      <span class="mono muted">ID {{ row.theaterId }}</span>
      <span class="kind" :title="kind.text">{{ kind.label }}</span>
      <button class="pill" title="The customer's and the reference's full rows" @click="openFillDetails(row.theaterId)">
        <Info :size="13" /> Details
      </button>
    </div>

    <table class="compare">
      <thead>
        <tr>
          <th class="col-who" />
          <th class="col-ffa number">FFA</th>
          <th>Name</th>
          <th>Street</th>
          <th class="col-town">Town</th>
          <th class="col-match" />
        </tr>
      </thead>
      <tbody>
        <tr class="own">
          <td class="who">
            {{ customer }}
            <span class="sub">customer</span>
          </td>
          <td class="number mono ffa">
            <span v-if="row.currentFfa !== null">{{ row.currentFfa }}</span>
            <span v-else class="mark">not a number</span>
          </td>
          <td>{{ row.name }}</td>
          <td>{{ row.street }}</td>
          <td>{{ town(row.postalCode, row.city) }}</td>
          <td />
        </tr>

        <tr v-if="sameCinema">
          <td class="who">
            {{ sameCinema.source }}
            <span class="sub mono">{{ sameCinema.id }}</span>
          </td>
          <td class="number mono ffa"><span class="mark">{{ sameCinema.ffaNr }}</span></td>
          <td><span :class="{ mark: differs(sameCinema.name, row.name) }">{{ sameCinema.name }}</span></td>
          <td><span :class="{ mark: differs(sameCinema.street, row.street) }">{{ sameCinema.street }}</span></td>
          <td>{{ town(sameCinema.postalCode, sameCinema.city) }}</td>
          <td class="match">
            <span>same cinema</span>
            <span v-if="sameCinema.numberStatus === 'disputed'" class="warn">number disputed</span>
          </td>
        </tr>

        <tr v-for="holder in row.referenceHolders" :key="`${holder.source}|${holder.id}`">
          <td class="who">
            {{ holder.source }}
            <span class="sub mono">{{ holder.id }}</span>
          </td>
          <td class="number mono muted">{{ holder.ffa }}</td>
          <td><span :class="{ mark: differs(holder.name, row.name) }">{{ holder.name }}</span></td>
          <td><span :class="{ mark: differs(holder.street, row.street) }">{{ holder.street }}</span></td>
          <td>
            <span :class="{ mark: differs(holder.city, row.city) }">{{ town(holder.postalCode, holder.city) }}</span>
          </td>
          <td class="match"><span>has the customer's number</span></td>
        </tr>
      </tbody>
    </table>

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
        <span class="tag" :class="{ open: assessmentOpen }">{{ assessedBy }}</span>
        <button v-if="assessmentOpen" class="pill" :disabled="busy" @click="confirm"><Check :size="13" /> Confirm</button>
        <button class="icon-button" title="Clear the assessment" :disabled="busy" @click="assess(null)">
          <Undo2 :size="13" />
        </button>
      </template>
      <span class="spacer" />
      <button class="disclose" :aria-expanded="open" @click="open = !open">
        <ChevronRight :size="13" class="chevron" :class="{ open }" />
        Why{{ row.assessment?.note ? " · note" : "" }}
      </button>
    </div>

    <div v-if="open" class="explain">
      <p v-if="row.reason">{{ row.reason }}</p>
      <p v-if="row.assessment?.note" class="note">
        <span class="muted">{{ assessedBy }}:</span> {{ row.assessment.note }}
      </p>
    </div>
    <p v-if="error" class="error">{{ error }}</p>
  </li>
</template>

<style scoped>
.differ-item {
  display: grid;
  gap: var(--space-xs);
  padding: var(--space-sm) 0;
  border-bottom: 1px solid var(--hairline);
}

.differ-item:last-child {
  border-bottom: 0;
}

.differ-item.current {
  /* The band reaches 8px past the item, so its rounded corners don't clip the text. */
  border-radius: var(--radius-md);
  background: var(--surface-2);
  box-shadow: 0 0 0 var(--space-xs) var(--surface-2);
}

.item-head,
.item-foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-xs);
  min-height: var(--control-height);
}

.spacer {
  flex: 1;
}

.strong {
  font-weight: 500;
}

.kind {
  padding: 2px 8px;
  border-radius: var(--radius-pill);
  background: var(--warn-band);
  color: var(--warn);
  font-size: var(--text-caption);
  font-weight: 500;
}

p {
  margin: 0;
}


.col-who {
  width: 112px;
}

.col-ffa {
  width: 96px;
}

.col-town {
  width: 20%;
}

.col-match {
  width: 150px;
}






.who {
  font-weight: 500;
}

.sub {
  display: block;
  color: var(--ink-tertiary);
  font-size: var(--text-caption);
  font-weight: 400;
}

.ffa {
  font-weight: 500;
}

/* What differs from the customer's record. */
.mark {
  padding: 0 var(--space-xxs);
  margin: 0 calc(-1 * var(--space-xxs));
  border-radius: var(--radius-xs);
  background: var(--warn-band);
}

.match span {
  display: block;
  font-size: var(--text-caption);
}

.warn {
  color: var(--warn);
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

.explain {
  display: grid;
  gap: var(--space-xxs);
  padding: var(--space-xxs) var(--space-sm);
  border-left: 2px solid var(--hairline);
  color: var(--ink-subtle);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

.error {
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
