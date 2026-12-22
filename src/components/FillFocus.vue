<script setup lang="ts">
import { peerEvidence, suggestions, team } from "../team";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { ArrowLeft, ArrowRight, Bot, Check, Copy, Info, Undo2, Users, X } from "lucide-vue-next";
import FillDetailsDialog from "./FillDetailsDialog.vue";
import FillNumberField from "./FillNumberField.vue";
import ReferenceIssueDialog from "./ReferenceIssueDialog.vue";
import ReferenceIssueItem from "./ReferenceIssueItem.vue";
import { api } from "../api";
import {
  awaitsPerson,
  closeFillFocus,
  confirmFill,
  decideFill,
  focusDecision,
  errorMessage,
  openFillDetails,
  openFillFocus,
  skippedReview,
  skipTheater,
  refreshReference,
  state,
} from "../store";
import { differs } from "../textDiffers";
import type { DetailOtherTheater, FillCandidate, FillDecision, FillRow, FillVerdict } from "../types";

/**
 * The review of the selected customer, one theater at a time over the whole window, for working through it
 * by keyboard. Each decision moves on to the next theater; Undo takes the last one back.
 */
const verdicts: Record<FillVerdict, string> = {
  same: "same cinema",
  sameAddress: "same address, other name",
  sameName: "same name, other address",
};
const UNDO_SHOWN_MS = 6000;

/** Fixed when the screen opens, so a decided theater keeps its place and Back returns to it. */
const queue = state.fill.focus!.ids;
const position = ref(0);
const rowsById = computed(() => new Map((state.fill.rows.review ?? []).map((row) => [row.theaterId, row])));
const row = computed(() => (position.value < queue.length ? (rowsById.value.get(queue[position.value]) ?? null) : null));
const decidedCount = computed(() => queue.filter((id) => {
  const queued = rowsById.value.get(id);
  return queued && !awaitsPerson(queued);
}).length);
const progress = computed(() => (queue.length ? (100 * decidedCount.value) / queue.length : 100));
const focusTitles = { skipped: "Review skipped", assistant: "Review the assistant's decisions" } as const;
const focusTitle = computed(() => {
  const only = state.fill.focus?.only;
  return only ? focusTitles[only] : "Review, one theater at a time";
});

const busy = ref(false);
const error = ref<string | null>(null);
/** The number waiting for a second press because another theater has it. */
const confirming = ref<number | null>(null);
/** The last thing done, shown for a few seconds; a decision can be undone, a confirmation can't. */
const lastDone = ref<{ position: number; text: string; undoable: boolean } | null>(null);
const numberField = ref<InstanceType<typeof FillNumberField> | null>(null);
let lastDoneTimer: ReturnType<typeof setTimeout> | undefined;

const accepted = computed(() => (row.value?.decision?.kind === "accept" ? row.value.decision.ffaNr : null));
/** The assistant's suggestion: a number it may not accept, waiting for a person's Accept. */
const suggested = computed(() => (row.value?.decision?.kind === "suggest" ? row.value.decision.ffaNr : null));
const assistantOpen = computed(() => row.value?.decision?.by === "assistant" && !row.value.decision.confirmed);
/** A suggestion isn't confirmed; accepting its number decides the theater. */
const confirmable = computed(() => assistantOpen.value && suggested.value === null);
const decidable = computed(() => Boolean(row.value && awaitsPerson(row.value)));
/** Who decided what, in words: "AI suggests 1361", "Accepted 1361". */
const decisionHeadline = computed(() => {
  const decision = row.value?.decision;
  if (!decision) return "";
  const byAssistant = decision.by === "assistant";
  if (decision.kind === "suggest") return `AI suggests ${decision.ffaNr}`;
  if (decision.kind === "accept") return byAssistant ? `AI accepted ${decision.ffaNr}` : `Accepted ${decision.ffaNr}`;
  return byAssistant ? "AI left it without a number" : "Left without a number";
});
const decisionStatus = computed(() => {
  const decision = row.value?.decision;
  if (!decision) return "";
  if (decision.by === "person") return "by a person";
  return decision.confirmed ? "confirmed by a person" : "waiting for you";
});
/** What the theater's FFA field gets: the decided number, or the run's proposal while nobody has decided. */
const outcome = computed(() => {
  const theater = row.value;
  const decided = assistantOpen.value ? "suggested" : "chosen";
  const label = theater?.decision?.by === "assistant" ? "AI" : "person";
  if (theater?.decision?.kind === "accept") return { text: String(theater.decision.ffaNr), kind: decided, label };
  if (theater?.decision?.kind === "reject") return { text: "stays empty", kind: decided, label };
  if (theater?.decision?.kind === "suggest") return { text: `${theater.decision.ffaNr}?`, kind: "suggested", label: "AI suggests" };
  if (theater?.proposedFfa != null) return { text: `${theater.proposedFfa}?`, kind: "proposed", label: "proposed" };
  return { text: "?", kind: "proposed", label: "no proposal" };
});

const town = (postalCode: string, city: string) => [postalCode, city].filter(Boolean).join(" ");
const candidateKey = (candidate: FillCandidate) => `${candidate.source}|${candidate.id}|${candidate.ffaNr}`;
const theaterName = (theater: FillRow) => theater.name || `theater ${theater.theaterId}`;
const inUse = (ffaNr: number) => Boolean(row.value?.numberInUse && ffaNr === row.value.proposedFfa);
function inUseWarning(ffaNr: number) {
  const ids = row.value?.numberHolders ?? [];
  if (ids.length === 0) return `Another theater of ${state.fill.selected} already has ${ffaNr}.`;
  return ids.length > 1 ? `Theaters ${ids.join(", ")} already have ${ffaNr}.` : `Theater ${ids[0]} already has ${ffaNr}.`;
}

type IssueKind = "several" | "otherAtAddress" | "onlyName" | "disputed" | "inUse" | "wouldGet" | "openAir" | "unusual";
type Field = "ffa" | "name" | "street" | "town";

/** The fields each issue is about, marked in the target and the candidates. */
const issueFields: Record<IssueKind, Field[]> = {
  several: ["ffa"],
  otherAtAddress: ["name"],
  onlyName: ["street", "town"],
  disputed: ["ffa"],
  inUse: ["ffa"],
  wouldGet: ["ffa"],
  openAir: ["ffa"],
  unusual: ["ffa"],
};

/**
 * Why the run left the theater to a person, worked out in the order of its rules (first_rules, then the
 * customer's other theaters and number_fits in fill.rs); keep the two in step. Null when it can't tell.
 */
function issueOf(theater: FillRow): IssueKind | null {
  if (!theater.candidates.length) return null;
  const same = theater.candidates.filter((candidate) => candidate.verdict === "same");
  if (same.length > 1) return "several";
  if (!same.length) return theater.candidates.some((candidate) => candidate.verdict === "sameAddress") ? "otherAtAddress" : "onlyName";
  if (same[0].numberStatus === "disputed") return "disputed";
  if (theater.numberInUse) return "inUse";
  // The run keeps no flag for a number that two automatic fills would share; only its sentence says so.
  if (theater.reason?.includes("would get it as well")) return "wouldGet";
  const digits = String(same[0].ffaNr).length;
  if (digits === 7) return "openAir";
  return digits === 4 ? null : "unusual";
}

const issue = computed(() => {
  const theater = row.value;
  const kind = theater ? issueOf(theater) : null;
  if (!theater || !kind) return null;
  const number = theater.proposedFfa;
  const texts: Record<IssueKind, [title: string, hint: string]> = {
    several: ["Several cinemas match", "Each marked candidate matches by name and address. Choose the one that is this theater."],
    otherAtAddress: ["Another cinema at this address", "The address agrees, the name doesn't. Is it this theater under another name?"],
    onlyName: ["Only the name matches", "The address doesn't agree. Did the theater move, or is it another cinema with the same name?"],
    disputed: ["Number disputed", `The sources of the reference disagree about ${number}. The dispute is below the candidates.`],
    inUse: ["Number already used", number !== null ? inUseWarning(number) : ""],
    wouldGet: ["Number would go to several theaters", `Other theaters of ${state.fill.selected} would get ${number} as well; only one can have it.`],
    openAir: ["Open-air number", `${number} has 7 digits, the number of an open-air or drive-in venue, but the name doesn't say it is one.`],
    unusual: ["Unusual number", `${number} doesn't have 4 digits, or 7 for an open-air venue; it may be a typo or a hall's number.`],
  };
  const [title, hint] = texts[kind];
  return { kind, title, hint };
});

const targetIssue = (field: Field) => Boolean(issue.value && issueFields[issue.value.kind].includes(field));
function candidateIssue(candidate: FillCandidate, field: Field) {
  const kind = issue.value?.kind;
  if (!kind || !issueFields[kind].includes(field)) return false;
  if (kind === "several") return candidate.verdict === "same";
  if (kind === "otherAtAddress") return candidate.verdict === "sameAddress";
  if (kind === "onlyName") return candidate.verdict === "sameName";
  return candidate.ffaNr === row.value?.proposedFfa;
}

/**
 * What to look at in each candidate, marked in orange: the fields the issue is about, every field that
 * differs from the target, and the number when the candidates' numbers differ.
 */
const candidateCards = computed(() => {
  const theater = row.value;
  if (!theater) return [];
  const numbersDiffer = new Set(theater.candidates.map((candidate) => candidate.ffaNr)).size > 1;
  return theater.candidates.map((candidate, index) => {
    const marks: Record<Field, boolean> = {
      ffa: candidateIssue(candidate, "ffa") || numbersDiffer,
      name: candidateIssue(candidate, "name") || differs(candidate.name, theater.name),
      street: candidateIssue(candidate, "street") || differs(candidate.street, theater.street),
      town:
        candidateIssue(candidate, "town") ||
        differs(candidate.postalCode, theater.postalCode) ||
        differs(candidate.city, theater.city),
    };
    const fields = (["name", "street", "town"] as const).filter((field) => marks[field]);
    const comparison = fields.length ? `Differs from the target: ${fields.join(", ")}` : "Name and address agree with the target";
    return { candidate, index, marks, comparison, involved: Object.values(marks).some(Boolean) };
  });
});

/** Which way the last move went, so the next theater slides in from that side. */
const direction = ref<"forward" | "back">("forward");
watch(position, (now, before) => {
  confirming.value = null;
  error.value = null;
  direction.value = now < before ? "back" : "forward";
});

function showLastDone(done: { position: number; text: string; undoable: boolean } | null) {
  clearTimeout(lastDoneTimer);
  lastDone.value = done;
  if (done) lastDoneTimer = setTimeout(() => (lastDone.value = null), UNDO_SHOWN_MS);
}

/** Runs a decision or a confirmation and, if it worked, moves on to the next theater. */
async function act(work: () => Promise<string | null>, text: string, undoable: boolean) {
  const at = position.value;
  busy.value = true;
  confirming.value = null;
  error.value = await work();
  busy.value = false;
  if (error.value) return;
  showLastDone({ position: at, text, undoable });
  if (position.value === at) position.value++;
}

function decide(decision: FillDecision) {
  const theater = row.value;
  if (!theater) return;
  const text =
    decision.kind === "accept" ? `Accepted ${decision.ffaNr} for ${theaterName(theater)}` : `${theaterName(theater)} left without a number`;
  void act(() => focusDecision(theater.theaterId, decision), text, true);
}

const teamOffers = computed(() => {
  const offers = new Map<number, string[]>();
  if (row.value) {
    for (const { event } of suggestions(state.fill.selected, row.value.theaterId)) {
      if (event.ffa === null) continue;
      const sources = offers.get(event.ffa) ?? [];
      sources.push(`${event.actor} for ${event.customer}`);
      offers.set(event.ffa, sources);
    }
  }
  return Array.from(offers, ([ffa, sources]) => ({ ffa, sources: sources.join(", ") }));
});

/** Numbers accepted at other customers without an approved reference: shown, never offered with a button or Y. */
const acceptedElsewhere = computed(() => {
  const numbers = new Map<number, { disputed: boolean; sources: string[] }>();
  if (row.value) {
    for (const { event, evidence } of peerEvidence(state.fill.selected, row.value.theaterId)) {
      const entry = numbers.get(evidence.ffa) ?? { disputed: evidence.disputed, sources: [] };
      entry.sources.push(`${event.actor} for ${event.customer} (${event.name || "no name"})`);
      numbers.set(evidence.ffa, entry);
    }
  }
  return Array.from(numbers, ([ffa, { disputed, sources }]) => ({ ffa, disputed, sources: sources.join(", ") }));
});

// Preserve the AI shortcut and never choose between conflicting team numbers.
const teamShortcut = computed(() =>
  decidable.value && !assistantOpen.value && teamOffers.value.length === 1 ? teamOffers.value[0].ffa : null
);

function takeSuggestion() {
  if (teamShortcut.value !== null) accept(teamShortcut.value);
  else if (suggested.value !== null && decidable.value) accept(suggested.value);
  else confirm();
}

function confirm() {
  const theater = row.value;
  if (!theater || !confirmable.value) return;
  void act(() => confirmFill([theater.theaterId]), `Confirmed the AI's decision for ${theaterName(theater)}`, false);
}

function accept(ffaNr: number) {
  if (inUse(ffaNr) && confirming.value !== ffaNr) confirming.value = ffaNr;
  else decide({ kind: "accept", ffaNr });
}

/** Choosing what the AI already chose confirms it. */
function chooseCandidate(index: number) {
  const candidate = row.value?.candidates[index];
  if (!candidate || !decidable.value) return;
  if (accepted.value === candidate.ffaNr) confirm();
  else accept(candidate.ffaNr);
}

function noNumber() {
  if (!decidable.value) return;
  if (row.value?.decision?.kind === "reject") confirm();
  else decide({ kind: "reject" });
}

/** The open differences between two cinemas over a candidate's number: what makes it disputed. */
const disputes = computed(() => {
  const numbers = new Set((row.value?.candidates ?? []).map((candidate) => String(candidate.ffaNr)));
  return state.reference.issues.filter(
    (issue) =>
      !issue.settled &&
      issue.b !== null &&
      (numbers.has(String(issue.ffaNr)) || numbers.has(issue.a.ffa) || numbers.has(issue.b.ffa)),
  );
});

/** The customer's theaters that have or would get the proposed number, read from the details like the disputes above. */
const holders = ref<DetailOtherTheater[]>([]);
const holdersError = ref<string | null>(null);
const holderRelations = ["candidateNumber", "getsCandidateNumber"];
watch(
  // numberInUse is read directly, not through issueOf: a row whose first issue is another one (e.g. a
  // sameAddress candidate) can still have its number in use, and the "number in use" badge shows for it.
  () =>
    [
      row.value?.theaterId,
      Boolean(row.value?.numberInUse || row.value?.reason?.includes("would get it as well")),
    ] as const,
  async ([theaterId, wanted]) => {
    holders.value = [];
    holdersError.value = null;
    const customer = state.fill.selected;
    if (!customer || !theaterId || !wanted) return;
    try {
      const details = await api.fillDetails(customer, theaterId);
      if (row.value?.theaterId !== theaterId) return;
      holders.value = details.otherTheaters.filter((other) => holderRelations.includes(other.relation));
    } catch (failure) {
      if (row.value?.theaterId === theaterId) holdersError.value = `Couldn't read the theaters with this number: ${errorMessage(failure)}`;
    }
  },
  { immediate: true },
);

/** A click on a candidate tile: the same as its number key. */
function clickCandidate(index: number) {
  if (!busy.value) chooseCandidate(index);
}

const suggestionAcceptable = computed(() => suggested.value !== null && decidable.value);
function clickSuggestion() {
  if (suggestionAcceptable.value && !busy.value && suggested.value !== null) accept(suggested.value);
}

/** Takes back a person's decision on the shown theater, so it can be decided again. */
async function reopen() {
  const theater = row.value;
  if (!theater) return;
  busy.value = true;
  if (lastDone.value?.position === position.value) showLastDone(null);
  // A confirmation has no Focus snapshot. Reopening it still clears the confirmed choice.
  error.value = theater.decision?.by === "assistant"
    ? await decideFill(theater.theaterId, { kind: "clear" })
    : await focusDecision(theater.theaterId, null);
  busy.value = false;
}

async function undo() {
  const done = lastDone.value;
  if (!done?.undoable) return;
  showLastDone(null);
  position.value = done.position;
  busy.value = true;
  error.value = await focusDecision(queue[done.position], null);
  busy.value = false;
}

/** Copies the text; the bar's status says what was copied. */
async function copy(text: string, failure: string) {
  try {
    await navigator.clipboard.writeText(text);
    showLastDone({ position: position.value, text: `Copied “${text}”`, undoable: false });
  } catch {
    error.value = failure;
  }
}

/** Copies the line that tells Claude which theater to look at. */
function copyForClaude() {
  const theater = row.value;
  if (!theater) return;
  const line = `matchduck review item ${state.fill.selected} ${theater.theaterId}`;
  void copy(line, `Couldn't copy. Give Claude this line: ${line}`);
}

/** Copies the theater's name and town, to look the cinema up on the web. */
function copyNameAndTown() {
  const theater = row.value;
  if (!theater) return;
  void copy([theater.name, theater.city].filter(Boolean).join(" "), "Couldn't copy the name and town.");
}

/** The keys of the screen, for the legend; a key that does nothing for the shown theater is greyed out. */
const keyLegend = computed(() => {
  const candidates = row.value?.candidates.length ?? 0;
  const shown = Boolean(row.value);
  return [
    { key: candidates > 1 ? `1–${Math.min(candidates, 9)}` : "1", action: "accept", available: decidable.value && candidates > 0 },
    { key: "F", action: "type number", available: decidable.value },
    { key: "N", action: "no number", available: decidable.value },
    { key: "Y", action: teamShortcut.value !== null ? "accept team" : suggested.value !== null ? "accept AI" : "confirm", available: teamShortcut.value !== null || confirmable.value || suggestionAcceptable.value },
    { key: "S", action: "copy name", available: shown },
    { key: "C", action: "copy ID", available: shown },
    { key: "D", action: "details", available: shown },
    { key: "← →", action: "back/skip", available: position.value > 0 || position.value < queue.length },
    { key: "Esc", action: "exit", available: true },
  ];
});

const back = () => position.value > 0 && position.value--;
function next() {
  if (busy.value || position.value >= queue.length) return;
  if (row.value && awaitsPerson(row.value)) skipTheater(row.value.theaterId);
  position.value++;
}

function onKey(event: KeyboardEvent) {
  if (event.ctrlKey || event.metaKey || event.altKey) return;
  // Typing a number in the field, and the details dialog with its own Escape, keep their keys.
  const target = event.target as HTMLElement | null;
  if (target?.closest("input, textarea, select") || state.fill.details || state.referenceDetails) return;
  const key = event.key.toLowerCase();
  if (key === "escape") {
    if (confirming.value !== null) confirming.value = null;
    else closeFillFocus();
  } else if (key === "arrowleft") back();
  else if (key === "arrowright") next();
  else if (busy.value || !row.value) return;
  else if (key === "enter" && confirming.value !== null) decide({ kind: "accept", ffaNr: confirming.value });
  else if (/^[1-9]$/.test(key)) chooseCandidate(Number(key) - 1);
  else if (key === "n") noNumber();
  else if (key === "f") numberField.value?.focus();
  else if (key === "s") copyNameAndTown();
  else if (key === "y" && !event.repeat) takeSuggestion();
  else if (key === "d") void openFillDetails(row.value.theaterId);
  else if (key === "c") copyForClaude();
  else return;
  event.preventDefault();
}

onMounted(() => {
  document.addEventListener("keydown", onKey);
  // The disputes come from the reference; Focus mode can open before the Fill page loaded it.
  void refreshReference().catch(() => undefined);
});
onBeforeUnmount(() => {
  document.removeEventListener("keydown", onKey);
  clearTimeout(lastDoneTimer);
});
</script>

<template>
  <div class="focus">
    <header class="bar">
      <span class="strong">{{ state.fill.selected }}</span>
      <span class="muted">{{ focusTitle }}</span>
      <span class="spacer" />
      <span v-if="queue.length" class="muted">
        {{ Math.min(position + 1, queue.length).toLocaleString() }} of {{ queue.length.toLocaleString() }} ·
        {{ decidedCount.toLocaleString() }} decided
      </span>
      <button class="pill" @click="closeFillFocus"><X :size="13" /> Exit <kbd>Esc</kbd></button>
    </header>
    <div class="progress" role="progressbar" :aria-valuenow="Math.round(progress)" aria-valuemin="0" aria-valuemax="100">
      <span :style="{ width: `${progress}%` }" />
    </div>

    <main class="stage">
      <Transition :name="`turn-${direction}`" mode="out-in">
        <section v-if="!queue.length" key="empty" class="card done">
          <h1>Nothing to decide</h1>
          <p class="muted">Every theater in the review has a decision by a person, or one by the AI that a person confirmed.</p>
          <div><button class="pill active" @click="closeFillFocus">Exit</button></div>
        </section>

        <section v-else-if="position >= queue.length" key="end" class="card done">
          <h1>That was the last one</h1>
          <p class="muted">
            {{ decidedCount.toLocaleString() }} of {{ queue.length.toLocaleString() }} decided.
            <template v-if="skippedReview.length">
              Skipped theaters are still open.
            </template>
          </p>
          <div class="done-actions">
            <button class="pill" @click="back"><ArrowLeft :size="13" /> Back</button>
            <button v-if="skippedReview.length" class="pill active" @click="openFillFocus('skipped')">
              Review skipped ({{ skippedReview.length.toLocaleString() }})
            </button>
            <button class="pill" @click="closeFillFocus">Exit</button>
          </div>
        </section>

        <section v-else-if="!row" :key="`gone-${position}`" class="card done">
          <p class="muted">This theater is no longer in the review; a new run may have changed it.</p>
          <div><button class="pill active" @click="next">Next <ArrowRight :size="13" /></button></div>
        </section>

        <article v-else :key="row.theaterId" class="card theater">
          <section class="issue-banner">
            <p v-for="hint in team.referenceHints.filter(h => h.theater === row?.theaterId)" :key="hint.theater">
              Shared reference · FFA {{ hint.ffa }}
            </p>
            <span class="issue-title">{{ issue?.title ?? "Needs a person" }}</span>
            <p>{{ issue?.hint ?? row.reason ?? "The run found no number it is sure of." }}</p>
          </section>

          <section class="block">
            <div class="block-head">
              <span class="eyebrow">Target</span>
              <span class="spacer" />
              <button class="pill" title="Copy the name and town, to look the cinema up on the web" @click="copyNameAndTown">
                <Copy :size="13" /> Copy name and town <kbd>S</kbd>
              </button>
              <button class="pill" title="The theater's and the candidates' full rows" @click="openFillDetails(row.theaterId)">
                <Info :size="13" /> Details <kbd>D</kbd>
              </button>
            </div>
            <div class="target">
              <div class="target-record">
                <div class="muted">{{ state.fill.selected }}, ID <span class="mono">{{ row.theaterId }}</span></div>
                <div class="target-name"><span :class="{ issue: targetIssue('name') }">{{ row.name || "no name" }}</span></div>
                <div class="muted">
                  <span :class="{ issue: targetIssue('street') }">{{ row.street }}</span>,
                  <span :class="{ issue: targetIssue('town') }">{{ town(row.postalCode, row.city) }}</span>
                </div>
              </div>
              <div class="target-ffa">
                <span class="muted">FFA</span>
                <span class="mono" :class="{ issue: targetIssue('ffa') }">
                  <Transition name="swap" mode="out-in">
                    <span :key="outcome.text" class="outcome" :class="outcome.kind">{{ outcome.text }}</span>
                  </Transition>
                </span>
                <span class="muted">{{ outcome.label }}</span>
              </div>
            </div>
          </section>

          <section class="block">
            <div class="block-head">
              <span class="eyebrow">Candidates</span>
            </div>
            <p v-if="!row.candidates.length" class="muted">No reference cinema comes close; type the number if you know it.</p>
            <div v-if="row.candidates.length" class="sides">
              <div
                v-for="{ candidate, index, marks, comparison, involved } in candidateCards"
                :key="candidateKey(candidate)"
                class="side"
                :style="{ '--order': index }"
                :class="{
                  right: accepted === candidate.ffaNr && !assistantOpen,
                  suggested: (accepted === candidate.ffaNr && assistantOpen) || suggested === candidate.ffaNr,
                  involved,
                  clickable: decidable,
                }"
                :role="decidable ? 'button' : undefined"
                :tabindex="decidable ? 0 : undefined"
                :title="decidable ? `Accept ${candidate.ffaNr}` : undefined"
                @click="clickCandidate(index)"
                @keydown.enter.space.prevent.stop="clickCandidate(index)"
              >
                <div class="side-head">
                  <kbd v-if="index < 9">{{ index + 1 }}</kbd>
                  <span class="side-source">{{ candidate.source }}</span>
                  <span class="mono muted">ID {{ candidate.id }}</span>
                  <span class="spacer" />
                  <span class="mono side-ffa" :class="{ issue: marks.ffa }">{{ candidate.ffaNr }}</span>
                </div>
                <div><span :class="{ issue: marks.name }">{{ candidate.name || "no name" }}</span></div>
                <div class="muted">
                  <span :class="{ issue: marks.street }">{{ candidate.street }}</span>,
                  <span :class="{ issue: marks.town }">{{ town(candidate.postalCode, candidate.city) }}</span>
                </div>
                <div class="comparison" :class="{ warn: comparison.startsWith('Differs') }">{{ comparison }}</div>
                <div class="side-foot">
                  <span class="match" :title="`Score ${candidate.score.toFixed(2)}`">{{ verdicts[candidate.verdict] }}</span>
                  <span v-if="candidate.numberStatus === 'disputed'" class="warn">number disputed</span>
                  <span v-if="inUse(candidate.ffaNr)" class="warn" :title="inUseWarning(candidate.ffaNr)">number in use</span>
                </div>
              </div>
            </div>
          </section>

          <Transition name="reveal">
            <section v-if="holders.length || holdersError" class="block">
              <div class="block-head">
                <span class="eyebrow">{{ holders.length > 1 ? `Theaters with this number ${holders.length}` : "Theater with this number" }}</span>
              </div>
              <p v-if="holdersError" class="error">{{ holdersError }}</p>
              <div v-if="holders.length" class="sides">
                <div v-for="holder in holders" :key="holder.theaterId" class="side">
                  <div class="side-head">
                    <span class="side-source">{{ state.fill.selected }}</span>
                    <span class="mono muted">ID {{ holder.theaterId }}</span>
                    <span class="spacer" />
                    <span class="mono side-ffa">{{ holder.currentFfa === null ? holder.getsFfa : "" }}</span>
                  </div>
                  <div>{{ holder.name || "no name" }}</div>
                  <div class="muted">{{ holder.street }}, {{ town(holder.postalCode, holder.city) }}</div>
                  <div class="side-foot">
                    <span class="match">{{ holder.relation === "candidateNumber" ? "has the number" : "would get the number" }}</span>
                  </div>
                </div>
              </div>
            </section>
          </Transition>

          <Transition name="reveal">
            <section v-if="disputes.length" class="block">
              <div class="block-head">
                <span class="eyebrow">{{ disputes.length === 1 ? "Dispute" : `Disputes ${disputes.length}` }}</span>
              </div>
              <ul class="disputes">
                <ReferenceIssueItem v-for="dispute in disputes" :key="dispute.key" :issue="dispute" />
              </ul>
            </section>
          </Transition>

          <section v-for="offer in teamOffers" :key="offer.ffa" class="decision team-offer">
            <div class="decision-head">
              <Users :size="16" class="decision-icon" />
              <span class="strong">Team suggests FFA {{ offer.ffa }}</span>
              <span class="spacer" />
              <button v-if="decidable" class="pill active" :disabled="busy" @click="accept(offer.ffa)">
                <Check :size="13" /> Accept {{ offer.ffa }} <kbd v-if="teamShortcut === offer.ffa">Y</kbd>
              </button>
            </div>
            <span class="muted">Accepted by {{ offer.sources }}</span>
          </section>

          <section v-for="entry in acceptedElsewhere" :key="entry.ffa" class="decision team-evidence">
            <div class="decision-head">
              <Users :size="16" class="decision-icon" />
              <span class="strong">Accepted elsewhere: FFA {{ entry.ffa }}</span>
            </div>
            <span class="muted">Accepted by {{ entry.sources }}</span>
            <span class="muted">
              {{ entry.disputed ? "The reference has several numbers for this cinema." : "No approved shared number confirms it." }}
              Check that it is the same cinema.
            </span>
          </section>

          <section
            v-if="row.decision"
            class="decision"
            :class="{ clickable: suggestionAcceptable }"
            :role="suggestionAcceptable ? 'button' : undefined"
            :tabindex="suggestionAcceptable ? 0 : undefined"
            :title="suggestionAcceptable ? `Accept ${suggested}` : undefined"
            @click="clickSuggestion"
            @keydown.enter.space.prevent.stop="clickSuggestion"
          >
            <div class="decision-head">
              <Bot v-if="row.decision.by === 'assistant'" :size="15" class="decision-icon" />
              <span class="strong">{{ decisionHeadline }}</span>
              <span class="muted">{{ decisionStatus }}</span>
              <span class="spacer" />
              <kbd v-if="suggestionAcceptable">Y</kbd>
              <button v-if="confirmable" class="pill active" :disabled="busy" @click="confirm">
                <Check :size="13" /> Confirm <kbd>Y</kbd>
              </button>
              <!-- A suggestion writes nothing, so there is nothing to undo; another choice replaces it. -->
              <button v-else-if="suggested === null" class="pill" :disabled="busy" @click="reopen"><Undo2 :size="13" /> Undo</button>
            </div>
            <p v-if="row.decision.note" class="decision-note">{{ row.decision.note }}</p>

          </section>

          <Transition name="reveal">
            <div v-if="confirming !== null" class="confirm">
              <span class="warn">{{ inUseWarning(confirming) }} Give it to this theater as well?</span>
              <span class="spacer" />
              <button class="pill active" :disabled="busy" @click="decide({ kind: 'accept', ffaNr: confirming })">
                Accept anyway <kbd>Enter</kbd>
              </button>
              <button class="pill" @click="confirming = null">Cancel <kbd>Esc</kbd></button>
            </div>
          </Transition>

          <div v-if="decidable" class="actions">
            <kbd>F</kbd>
            <FillNumberField ref="numberField" :disabled="busy" @accept="accept" />
            <span class="spacer" />
            <button v-if="row.decision?.kind !== 'reject'" class="pill" :disabled="busy" @click="decide({ kind: 'reject' })">
              No number <kbd>N</kbd>
            </button>
          </div>
          <Transition name="reveal">
            <p v-if="error" class="error">{{ error }}</p>
          </Transition>
        </article>
      </Transition>
    </main>

    <footer class="nav">
      <button class="pill" :disabled="position === 0" @click="back"><ArrowLeft :size="13" /> Back <kbd>←</kbd></button>
      <button class="pill" :disabled="busy || position >= queue.length" @click="next">
        {{ row && !awaitsPerson(row) ? "Next" : "Skip" }} <ArrowRight :size="13" /> <kbd>→</kbd>
      </button>
      <button
        class="pill"
        title="Copy a line that names this theater, to give to Claude: “figure out …”"
        :disabled="!row"
        @click="copyForClaude"
      >
        <Copy :size="13" /> Copy ID for Claude <kbd>C</kbd>
      </button>
      <span class="spacer" />
      <Transition name="reveal" mode="out-in">
        <div v-if="lastDone" :key="lastDone.text" class="last-done" role="status">
          <span>{{ lastDone.text }}</span>
          <button v-if="lastDone.undoable" class="pill" :disabled="busy" @click="undo"><Undo2 :size="13" /> Undo</button>
        </div>
      </Transition>
      <span class="spacer" />
      <dl class="key-legend" aria-label="Keys">
        <div v-for="entry in keyLegend" :key="entry.key" :class="{ unavailable: !entry.available }">
          <dt><kbd>{{ entry.key }}</kbd></dt>
          <dd>{{ entry.action }}</dd>
        </div>
      </dl>
    </footer>

    <FillDetailsDialog v-if="state.fill.details" />
    <ReferenceIssueDialog v-if="state.referenceDetails" />
  </div>
</template>

<style scoped>
.focus {
  --ease-out: cubic-bezier(0.2, 0.8, 0.2, 1);
  position: relative;
  display: grid;
  grid-template-rows: auto auto 1fr auto;
  height: 100%;
  background: var(--canvas);
  animation: focus-in 240ms var(--ease-out);
}

@keyframes focus-in {
  from {
    opacity: 0;
    transform: scale(0.985);
  }
}

/* Moving on slides the theater out to the side it goes and the next one in from the other; Back reverses it.
   Short, so working through the review by keyboard never waits on it. */
.turn-forward-enter-active,
.turn-back-enter-active {
  transition:
    opacity 180ms ease-out,
    transform 220ms var(--ease-out);
}

.turn-forward-leave-active,
.turn-back-leave-active {
  transition:
    opacity 110ms ease-in,
    transform 110ms ease-in;
}

.turn-forward-enter-from,
.turn-back-leave-to {
  opacity: 0;
  transform: translateX(28px);
}

.turn-forward-leave-to,
.turn-back-enter-from {
  opacity: 0;
  transform: translateX(-28px);
}

/* A part that appears on the shown theater (a dispute read later, the in-use question, the last action) eases in. */
.reveal-enter-active {
  transition:
    opacity 180ms ease-out,
    transform 220ms var(--ease-out);
}

.reveal-leave-active {
  transition: opacity 120ms ease-in;
}

.reveal-enter-from {
  opacity: 0;
  transform: translateY(-6px);
}

.reveal-leave-to {
  opacity: 0;
}

.swap-enter-active,
.swap-leave-active {
  transition:
    opacity 120ms ease,
    transform 160ms var(--ease-out);
}

.swap-enter-from {
  opacity: 0;
  transform: translateY(4px);
}

.swap-leave-to {
  opacity: 0;
  transform: translateY(-4px);
}

/* The candidates rise in one after another. "backwards" lets go of the transform afterwards, so the hover lift works. */
.theater .side {
  animation: rise 260ms var(--ease-out) backwards;
  animation-delay: calc(60ms + var(--order, 0) * 45ms);
}

@keyframes rise {
  from {
    opacity: 0;
    transform: translateY(8px);
  }
}

h1 {
  margin: 0;
  font-size: var(--text-card-title);
  font-weight: 500;
}

p {
  margin: 0;
}

.bar,
.nav {
  display: flex;
  align-items: center;
  gap: var(--space-sm);
  padding: var(--space-sm) var(--space-lg);
  background: var(--surface-1);
}

.nav {
  flex-wrap: wrap;
}

.bar {
  border-bottom: 1px solid var(--hairline);
}

.nav {
  border-top: 1px solid var(--hairline);
}

.spacer {
  flex: 1;
}

.strong {
  font-weight: 500;
}

.progress {
  height: 3px;
  background: var(--surface-3);
}

.progress span {
  display: block;
  height: 100%;
  background: var(--primary);
  transition: width 420ms var(--ease-out);
}

.stage {
  overflow: hidden auto;
  padding: var(--space-xl) var(--space-lg);
}

.card.theater,
.card.done {
  display: grid;
  gap: var(--space-md);
  max-width: 1120px;
  margin: 0 auto;
  padding: var(--space-lg);
}

.done-actions {
  display: flex;
  gap: var(--space-xs);
}

.block {
  display: grid;
  gap: var(--space-xs);
}

.block-head,
.decision-head,
.actions,
.confirm {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-xs);
}

/* As a card header: the button height, so a section label sits at the same height with or without a button. */
.block-head {
  min-height: var(--control-height);
}


/* Section labels: eyebrow type, so they read as taxonomy rather than content. */
.eyebrow {
  color: var(--ink-tertiary);
  font-size: var(--text-eyebrow);
  font-weight: 500;
  letter-spacing: 0.4px;
  text-transform: uppercase;
}

/* The theater being decided: one full-width record above its candidates, its name at title size. */
.target {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-start;
  gap: var(--space-sm) var(--space-lg);
  padding: var(--space-sm) var(--space-md);
  border: 1px solid var(--hairline-strong);
  border-radius: var(--radius-md);
  background: var(--surface-1);
  overflow-wrap: anywhere;
}

.target-record {
  display: grid;
  flex: 1 1 320px;
  gap: var(--space-xxs);
}

.target-name {
  font-size: var(--text-card-title);
  font-weight: 500;
  letter-spacing: -0.4px;
  line-height: 1.25;
}

.target-ffa {
  display: grid;
  justify-items: end;
  gap: var(--space-xxs);
  font-size: var(--text-caption);
}

/* Candidates and note: the .item-card classes in styles.css. The AI's unconfirmed choice is grey,
   as orange here means only the issue. */
.side.involved:not(.right) {
  border-color: var(--warn-border);
}

.side.suggested {
  border-color: var(--hairline-tertiary);
  background: var(--surface-3);
}

.side-head kbd {
  align-self: center;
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

.comparison {
  margin-top: var(--space-xxs);
  color: var(--ink-subtle);
  font-size: var(--text-caption);
  font-weight: 500;
}

/* Inline-block, so the swap of a changed outcome can move it. */
.outcome {
  display: inline-block;
  font-weight: 500;
}

.outcome.proposed {
  color: var(--ink-subtle);
}

.outcome.suggested {
  color: var(--ink);
}

.outcome.chosen {
  color: var(--good);
}

/* The issue the run left to a person, in orange, as are the fields in the target and the candidates it is about.
   Orange means only that here, so other differences and the AI's choice stay grey. */
.issue-banner {
  display: grid;
  gap: var(--space-xxs);
  padding: var(--space-sm) var(--space-md);
  border: 1px solid var(--warn-border);
  border-radius: var(--radius-md);
  background: var(--warn-band);
  line-height: 1.45;
  overflow-wrap: anywhere;
}

.issue-banner .eyebrow {
  color: var(--warn);
}

.issue-title {
  color: var(--warn);
  font-size: var(--text-card-title);
  font-weight: 500;
  letter-spacing: -0.4px;
  line-height: 1.25;
}

.issue {
  padding: 0 var(--space-xxs);
  margin: 0 calc(-1 * var(--space-xxs));
  border-radius: var(--radius-xs);
  background: var(--warn-band);
  color: var(--warn);
  font-weight: 500;
}

/* The decision as a plain box: who and what on one line, the reason below in body text. */
.decision {
  display: grid;
  gap: var(--space-xs);
  padding: var(--space-sm) var(--space-md);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.decision-icon {
  color: var(--ink-subtle);
}

.disputes {
  display: grid;
  gap: var(--space-xs);
  margin: 0;
  padding: 0;
  list-style: none;
}

/* A tile that accepts on click: it lifts and takes the accent border on hover, as buttons do. */
.clickable {
  cursor: pointer;
  transition:
    transform 0.12s ease,
    border-color 0.12s ease,
    background-color 0.12s ease;
}

/* Doubled class: outweighs the orange and grey borders of .side.involved and .side.suggested. */
.clickable.clickable:hover {
  transform: translateY(-2px);
  border-color: var(--primary);
  background: var(--surface-1);
}

.clickable:active {
  transform: translateY(0);
}

.clickable:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 2px;
}

@media (prefers-reduced-motion: reduce) {
  .clickable,
  .clickable:hover {
    transition: none;
    transform: none;
  }
}

.decision-note {
  color: var(--ink);
  line-height: 1.5;
  overflow-wrap: anywhere;
}

.confirm {
  padding: var(--space-xs) var(--space-sm);
  border-radius: var(--radius-md);
  background: var(--warn-band);
}

.warn {
  color: var(--warn);
}

/* The keys at the bottom right: one line at button height; a key that does nothing for the shown theater is greyed out. */
.key-legend {
  display: flex;
  align-items: center;
  gap: var(--space-sm);
  height: var(--control-height);
  margin: 0;
  padding: 0 var(--space-sm);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-md);
  background: var(--surface-2);
  color: var(--ink-subtle);
  font-size: var(--text-caption);
  white-space: nowrap;
}

.key-legend div {
  display: flex;
  align-items: center;
  gap: var(--space-xxs);
  transition: opacity 160ms ease;
}

.key-legend dt,
.key-legend dd {
  margin: 0;
  line-height: 1;
}

.key-legend .unavailable {
  opacity: 0.4;
}

.last-done {
  display: flex;
  align-items: center;
  gap: var(--space-sm);
  font-size: var(--text-body-sm);
}

/* A key hint on a button or beside a candidate; it takes the colour of what it sits on. */
kbd {
  min-width: 18px;
  padding: 0 var(--space-xxs);
  border: 1px solid currentColor;
  border-radius: var(--radius-xs);
  font-family: var(--mono);
  font-size: 11px;
  line-height: 16px;
  text-align: center;
  opacity: 0.55;
}

.error {
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
