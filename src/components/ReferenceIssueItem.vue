<script setup lang="ts">
import { computed, ref } from "vue";
import { Check, Info, Undo2 } from "lucide-vue-next";
import { assessReferenceIssue, confirmReferenceAssessments, openReferenceDetails, state } from "../store";
import type { IssueSide, IssueVerdict, ReferenceIssue } from "../types";

/**
 * One difference in the reference: its sides, and for a difference between two cinemas the assessment.
 * A person's verdict settles it at once; the assistant's waits here for Confirm.
 */
const props = defineProps<{ issue: ReferenceIssue }>();

const busy = ref(false);
const error = ref<string | null>(null);

const sides = computed(() => (props.issue.b ? [props.issue.a, props.issue.b] : [props.issue.a]));
const place = (side: IssueSide) =>
  [side.street, [side.postalCode, side.city].filter(Boolean).join(" ")].filter(Boolean).join(", ");

const verdicts = computed<{ verdict: IssueVerdict; label: string; title: string }[]>(() => {
  const { a, b, kind } = props.issue;
  if (!b) return [];
  const right = (side: IssueSide, other: IssueSide) => ({
    label: `${side.source} ${side.id} right`,
    title: `${other.source} is wrong to give ${other.ffa} to ${other.name || `ID ${other.id}`}; its row leaves the reference.`,
  });
  return [
    { verdict: "aRight", ...right(a, b) },
    { verdict: "bRight", ...right(b, a) },
    {
      verdict: "bothRight",
      label: "Both right",
      title:
        kind === "cinemaDisputed"
          ? "These are two cinemas; each number is right."
          : "This is one cinema under two names or addresses; the number is right for both.",
    },
    { verdict: "unclear", label: "Unclear", title: "The data doesn't decide it; the difference stays open." },
  ];
});

const assessment = computed(() => props.issue.assessment);
const waiting = computed(() => assessment.value?.by === "assistant" && !assessment.value.confirmed);
const assessedBy = computed(() => {
  if (!assessment.value) return null;
  if (assessment.value.by === "person") return "person";
  return assessment.value.confirmed ? "assistant, confirmed" : "assistant, not confirmed";
});
/** Which side a confirmed or suggested verdict finds wrong. */
const wrong = computed(() => {
  const verdict = assessment.value?.verdict;
  return verdict === "aRight" ? props.issue.b : verdict === "bRight" ? props.issue.a : null;
});

async function run(work: () => Promise<string | null>) {
  busy.value = true;
  error.value = await work();
  busy.value = false;
}
const assess = (verdict: IssueVerdict | null) => run(() => assessReferenceIssue(props.issue.key, verdict));
const confirm = () => run(() => confirmReferenceAssessments([props.issue.key]));
</script>

<template>
  <li class="issue" :class="{ current: state.referenceDetails?.key === issue.key }">
    <div class="sides">
      <div
        v-for="side in sides"
        :key="`${side.source}|${side.id}|${side.ffa}`"
        class="side"
        :class="{ wrong: wrong === side, suggested: wrong === side && waiting }"
      >
        <div class="side-head">
          <span class="strong">{{ side.source }}</span>
          <span class="mono muted">ID {{ side.id }}</span>
          <span v-if="wrong === side" class="tag" :class="{ open: waiting }">
            {{ waiting ? "wrong, says the assistant" : "left out" }}
          </span>
          <span class="spacer" />
          <span class="mono ffa">{{ side.ffa }}</span>
        </div>
        <div>{{ side.name || "no name" }}</div>
        <div class="muted">{{ place(side) || "no address" }}</div>
      </div>
    </div>
    <p class="detail muted">{{ issue.detail }}</p>

    <div v-if="issue.b" class="foot">
      <div class="segmented">
        <button
          v-for="option in verdicts"
          :key="option.verdict"
          :class="{ active: assessment?.verdict === option.verdict }"
          :title="option.title"
          :disabled="busy || state.changingReference"
          @click="assess(option.verdict)"
        >
          {{ option.label }}
        </button>
      </div>
      <template v-if="assessment">
        <span class="tag" :class="{ open: waiting }">{{ assessedBy }}</span>
        <button v-if="waiting" class="pill active" :disabled="busy || state.changingReference" @click="confirm">
          <Check :size="13" /> Confirm
        </button>
        <button
          class="icon-button"
          title="Remove the assessment; the difference is open again"
          :disabled="busy || state.changingReference"
          @click="assess(null)"
        >
          <Undo2 :size="13" />
        </button>
      </template>
      <span v-else-if="issue.settled" class="tag" title="A confirmed assessment of another difference found a row of this one wrong.">
        settled by another assessment
      </span>
      <span class="spacer" />
      <button class="pill" title="The full rows of both sides, and who else has the numbers" @click="openReferenceDetails(issue.key)">
        <Info :size="13" /> Details
      </button>
    </div>
    <p v-if="assessment?.note" class="note">
      <span class="muted">{{ assessedBy }}:</span> {{ assessment.note }}
    </p>
    <p v-if="error" class="error">{{ error }}</p>
  </li>
</template>

<style scoped>
.issue {
  display: grid;
  gap: var(--space-xxs);
  padding: var(--space-xs) 0;
  border-bottom: 1px solid var(--hairline);
}

.issue:last-child {
  border-bottom: 0;
}

.issue.current {
  border-radius: var(--radius-md);
  box-shadow: 0 0 0 var(--space-xs) var(--surface-2);
  background: var(--surface-2);
}

p {
  margin: 0;
}

.sides {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
  gap: var(--space-xs);
}

.side {
  min-width: 0;
  padding: var(--space-xs) var(--space-sm);
  border-radius: var(--radius-md);
  background: var(--surface-2);
  overflow-wrap: anywhere;
}

.current .side {
  background: var(--surface-3);
}

.side.wrong:not(.suggested) {
  color: var(--ink-subtle);
}

.side.wrong:not(.suggested) .ffa {
  text-decoration: line-through;
}

.side-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--space-xs);
}

.spacer {
  flex: 1;
}

.strong,
.ffa {
  font-weight: 500;
}

.detail,
.note {
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

.note {
  padding: var(--space-xxs) var(--space-sm);
  border-left: 2px solid var(--hairline);
}

.foot {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-xs);
  min-height: var(--control-height);
}

.error {
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
