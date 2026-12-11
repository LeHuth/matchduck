<script setup lang="ts">
import { computed, ref } from "vue";
import { Check, Info, Undo2 } from "lucide-vue-next";
import CopyHandle from "./CopyHandle.vue";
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
  return assessment.value.confirmed ? "AI, confirmed" : "AI";
});
/** Which side a confirmed or suggested verdict finds wrong. */
const wrong = computed(() => {
  const verdict = assessment.value?.verdict;
  return verdict === "aRight" ? props.issue.b : verdict === "bRight" ? props.issue.a : null;
});
/** Which sides it finds right: the other side, or with "Both right" both. */
const right = (side: IssueSide) => {
  const verdict = assessment.value?.verdict;
  return verdict === "bothRight" || (verdict === "aRight" && side === props.issue.a) || (verdict === "bRight" && side === props.issue.b);
};

async function run(work: () => Promise<string | null>) {
  busy.value = true;
  error.value = await work();
  busy.value = false;
}
const assess = (verdict: IssueVerdict | null) => run(() => assessReferenceIssue(props.issue.key, verdict));
const confirm = () => run(() => confirmReferenceAssessments([props.issue.key]));
</script>

<template>
  <li class="item-card" :class="{ current: state.referenceDetails?.key === issue.key }">
    <div class="sides">
      <div
        v-for="side in sides"
        :key="`${side.source}|${side.id}|${side.ffa}`"
        class="side"
        :class="{ wrong: wrong === side, right: right(side), suggested: waiting }"
      >
        <div class="side-head">
          <span class="side-source">{{ side.source }}</span>
          <span class="mono muted">ID {{ side.id }}</span>
          <span v-if="wrong === side && !waiting" class="tag">left out</span>
          <span class="spacer" />
          <span class="mono side-ffa">{{ side.ffa }}</span>
        </div>
        <div>{{ side.name || "no name" }}</div>
        <div class="muted">{{ place(side) || "no address" }}</div>
      </div>
    </div>
    <!-- With two sides the cards above already say all of it; only a one-sided difference needs the sentence. -->
    <p v-if="!issue.b" class="detail muted">{{ issue.detail }}</p>

    <p v-if="assessment?.note" class="item-note">
      {{ assessment.note }}
    </p>
    <div v-if="issue.b" class="item-foot">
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
      <CopyHandle label="Difference ID" :text="`matchduck reference difference ${issue.key}`" />
      <span v-if="assessment" class="tag" :class="{ open: waiting }">{{ assessedBy }}</span>
      <button class="pill" title="The full rows of both sides, and who else has the numbers" @click="openReferenceDetails(issue.key)">
        <Info :size="13" /> Details
      </button>
    </div>
    <p v-if="error" class="error">{{ error }}</p>
  </li>
</template>

<style scoped>
/* Card, sides, note, and foot: the .item-card classes in styles.css. */
.side.wrong:not(.suggested) {
  color: var(--ink-subtle);
}

.side.wrong:not(.suggested) .side-ffa {
  text-decoration: line-through;
}

.detail {
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

.error {
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
