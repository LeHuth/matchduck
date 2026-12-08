<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { Check, Info, Pencil, Plus, RefreshCw, RotateCw, Trash2, Undo2 } from "lucide-vue-next";
import FillCustomerDialog from "../components/FillCustomerDialog.vue";
import FillDetailsDialog from "../components/FillDetailsDialog.vue";
import FillExport from "../components/FillExport.vue";
import FillNumberField from "../components/FillNumberField.vue";
import FillReviewItem from "../components/FillReviewItem.vue";
import { ROW_LIMIT } from "../api";
import {
  assessFill,
  confirmFill,
  decideFill,
  errorMessage,
  openFillDetails,
  openFillTab,
  refreshFill,
  refreshReference,
  reloadFill,
  removeFillCustomer,
  runFill,
  selectFillCustomer,
  selectedFillCustomer,
  state,
  theaterSourceTables,
} from "../store";
import type {
  AssessmentVerdict,
  FillAssessment,
  FillCounts,
  FillCustomer,
  FillDecision,
  FillRow,
  FillStatus,
} from "../types";

const tabs: { status: FillStatus; label: string; count: keyof FillCounts; note: string }[] = [
  {
    status: "review",
    label: "Review",
    count: "review",
    note:
      "Accept a candidate, type the number, or leave the theater without one. Each decision is saved at once; a decided " +
      "theater stays in the list until the next run. Deciding a theater that the assistant decided replaces its decision.",
  },
  {
    status: "auto",
    label: "Automatic",
    count: "auto",
    note:
      "Exactly one reference cinema matches by name and address, its number is undisputed, and no other theater of the " +
      "customer has it. Reject a fill that is wrong.",
  },
  {
    status: "differs",
    label: "Differ",
    count: "differs",
    note:
      "matchduck never changes an existing number. These numbers disagree with the reference, or aren't numbers; they " +
      "are for someone to check in the customer's database. An assessment only records which number looks right. " +
      "The list is also in the view matchduck_fill_conflicts and in the conflicts file of the export.",
  },
  {
    status: "none",
    label: "No match",
    count: "none",
    note: "No reference cinema matches by name or address. Type the number if you know it.",
  },
  {
    status: "hasNumber",
    label: "Have a number",
    count: "hasNumber",
    note: "Nothing in the reference speaks against these numbers. matchduck leaves them unchanged.",
  },
  {
    status: "closed",
    label: "Closed",
    count: "closed",
    note:
      "The customer marks these theaters as closed, by the Geschlossen flag or by geschlossen, geschl. or closed in " +
      "the name. matchduck leaves them alone: no match, no review, no number.",
  },
];

const verdicts: { verdict: AssessmentVerdict; label: string; text: string }[] = [
  { verdict: "theaterRight", label: "Theater right", text: "The theater's number looks right." },
  { verdict: "referenceRight", label: "Reference right", text: "The reference looks right; check the customer's database." },
  { verdict: "unclear", label: "Unclear", text: "Unclear." },
];

/** Which rows of the review or the differences to show. */
type Scope = "all" | "open" | "assistant";

/** null: closed; "new": adding; otherwise the customer whose tables are edited. */
const editing = ref<FillCustomer | "new" | null>(null);
const confirmingRemove = ref(false);
const confirmingAll = ref(false);
const confirmError = ref<string | null>(null);
const scope = ref<Scope>("all");
const runError = ref<string | null>(null);
const filter = ref("");
const rowErrors = reactive(new Map<string, string>());
const busyRows = reactive(new Set<string>());

const fill = state.fill;
const customer = selectedFillCustomer;
const referenceEmpty = computed(() => !state.reference.numbers.total);
const tab = computed(() => tabs.find((candidate) => candidate.status === fill.tab) ?? tabs[0]);
const rows = computed(() => fill.rows[fill.tab] ?? null);
const cutOff = computed(() => (rows.value?.length ?? 0) >= ROW_LIMIT);

function matches(row: FillRow, needle: string): boolean {
  const numbers = [row.currentFfa, row.proposedFfa, row.decision?.kind === "accept" ? row.decision.ffaNr : null];
  return (
    [row.name, row.city].some((value) => value.toLowerCase().includes(needle)) ||
    [...numbers, ...row.candidates.map((candidate) => candidate.ffaNr)].some((number) => number !== null && String(number).includes(needle))
  );
}

const scopes = computed<{ value: Scope; label: string }[]>(() => {
  if (fill.tab === "review") return [{ value: "all", label: "All" }, { value: "open", label: "Open" }, { value: "assistant", label: "By the assistant" }];
  if (fill.tab === "differs") return [{ value: "all", label: "All" }, { value: "open", label: "Not assessed" }, { value: "assistant", label: "By the assistant" }];
  return [];
});

function inScope(row: FillRow): boolean {
  if (scope.value === "all" || !scopes.value.length) return true;
  const decided = fill.tab === "differs" ? row.assessment : row.decision;
  if (scope.value === "open") return !decided;
  return decided?.by === "assistant" && !decided.confirmed;
}

const shown = computed(() => {
  const needle = filter.value.trim().toLowerCase();
  return (rows.value ?? []).filter((row) => inScope(row) && (!needle || matches(row, needle)));
});

/** Drawing every theater of a tab at once makes the page slow, so the list grows in steps. */
const STEP = 50;
const drawn = ref(STEP);
const visible = computed(() => shown.value.slice(0, drawn.value));
watch([() => fill.tab, () => fill.selected, scope, filter], () => (drawn.value = STEP));

/** The assistant's decisions and assessments that no person confirmed yet. */
const assistantOpen = computed(() => {
  const counts = customer.value?.counts;
  return counts ? counts.assistantDecisions + counts.assistantAssessments : 0;
});
const assistantText = computed(() => {
  const counts = customer.value?.counts;
  if (!counts) return "";
  const plural = (count: number, one: string, several: string) => `${count.toLocaleString()} ${count === 1 ? one : several}`;
  const parts = [
    counts.assistantDecisions ? `decided ${plural(counts.assistantDecisions, "theater", "theaters")}` : "",
    counts.assistantAssessments ? `assessed ${plural(counts.assistantAssessments, "difference", "differences")}` : "",
  ].filter(Boolean);
  return `The assistant ${parts.join(" and ")} that no person has confirmed yet.`;
});

const town = (postalCode: string, city: string) => [postalCode, city].filter(Boolean).join(" ");
const address = (row: { street: string; postalCode: string; city: string }) =>
  [row.street, town(row.postalCode, row.city)].filter(Boolean).join(", ");
const origin = (row: FillRow) => row.candidates.find((candidate) => candidate.ffaNr === row.proposedFfa) ?? row.candidates[0];
const decisionText = (row: FillRow) =>
  row.decision?.kind === "accept" ? `Accepted ${row.decision.ffaNr}` : row.status === "auto" ? "Rejected" : "Left without a number";
const verdictText = (assessment: FillAssessment) => verdicts.find((option) => option.verdict === assessment.verdict)?.text ?? "";
const assessedBy = (assessment: FillAssessment) =>
  assessment.by === "person" ? "person" : assessment.confirmed ? "assistant, confirmed" : "assistant";
const assessmentOpen = (row: FillRow) => row.assessment?.by === "assistant" && !row.assessment.confirmed;

async function onRow(row: FillRow, work: () => Promise<string | null>) {
  busyRows.add(row.theaterId);
  const error = await work();
  if (error) rowErrors.set(row.theaterId, error);
  else rowErrors.delete(row.theaterId);
  busyRows.delete(row.theaterId);
}

const decide = (row: FillRow, decision: FillDecision | { kind: "clear" }) => onRow(row, () => decideFill(row.theaterId, decision));
const assess = (row: FillRow, verdict: AssessmentVerdict | null) => onRow(row, () => assessFill(row.theaterId, verdict));
const confirmRow = (row: FillRow) => onRow(row, () => confirmFill([row.theaterId]));

async function confirmAll() {
  confirmingAll.value = false;
  confirmError.value = await confirmFill();
}

function openTab(status: FillStatus, shownScope: Scope = "all") {
  scope.value = shownScope;
  openFillTab(status);
}

function showAssistant() {
  filter.value = "";
  openTab(customer.value?.counts.assistantDecisions ? "review" : "differs", "assistant");
}

async function runAgain() {
  if (!customer.value) return;
  runError.value = await runFill(customer.value.customer, customer.value.source);
}

async function remove() {
  confirmingRemove.value = false;
  if (customer.value) await removeFillCustomer(customer.value.customer);
}

watch(
  () => fill.selected,
  () => {
    rowErrors.clear();
    scope.value = "all";
    confirmingAll.value = false;
    confirmError.value = null;
  },
);

function showDiffers() {
  filter.value = "";
  openTab("differs");
}

/** The assistant may have changed decisions over MCP while the window was in the background. */
const reloadOnFocus = () => void reloadFill();

/** From this width on the details fit beside the list; below it they open as a dialog. */
const roomy = window.matchMedia("(min-width: 1560px)");
const docked = ref(roomy.matches);
const onRoomy = (event: MediaQueryListEvent) => (docked.value = event.matches);

onMounted(async () => {
  window.addEventListener("focus", reloadOnFocus);
  roomy.addEventListener("change", onRoomy);
  try {
    await Promise.all([refreshFill(), refreshReference()]);
  } catch (error) {
    state.notice = errorMessage(error);
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("focus", reloadOnFocus);
  roomy.removeEventListener("change", onRoomy);
});
</script>

<template>
  <div class="fill-page">
  <div class="fill">
    <header>
      <h1>Fill in FFA numbers</h1>
      <p class="muted">
        Compares a customer's theaters with the FFA reference by name and address, fills in the numbers it is sure of,
        and leaves the rest to you. A theater that has a number keeps it.
      </p>
    </header>

    <section v-if="!fill.customers.length" class="card">
      <div class="card-header">
        <span class="card-title">No customers yet</span>
      </div>
      <ol class="steps">
        <li>
          Import the customer's dump, such as the <code>Theater</code>, <code>Adresse</code>, and <code>Ort</code>
          tables of a VS database: click <strong>+</strong> next to <strong>Tables</strong>.
        </li>
        <li>Click <strong>Add customer</strong>, pick the theater table, and click <strong>Run</strong>.</li>
      </ol>
      <p v-if="referenceEmpty" class="warn empty-actions">
        The reference has no FFA numbers yet. Add its sources on the
        <button class="link" @click="state.page = 'reference'">Reference</button> page first.
      </p>
      <div v-else class="empty-actions">
        <button class="pill active" :disabled="fill.running" @click="editing = 'new'"><Plus :size="13" /> Add customer</button>
      </div>
    </section>

    <template v-else-if="customer">
      <section class="card">
        <div class="card-header wrap">
          <span class="card-title">Customer</span>
          <select :value="fill.selected" :disabled="fill.running" @change="selectFillCustomer(($event.target as HTMLSelectElement).value)">
            <option v-for="known in fill.customers" :key="known.customer" :value="known.customer">{{ known.customer }}</option>
          </select>
          <span class="spacer" />
          <template v-if="confirmingRemove">
            <button class="pill danger" @click="remove">Remove {{ customer.customer }} and its decisions</button>
            <button class="pill" @click="confirmingRemove = false">Cancel</button>
          </template>
          <template v-else>
            <button class="icon-button" title="Remove" :disabled="fill.running" @click="confirmingRemove = true">
              <Trash2 :size="13" />
            </button>
            <button class="icon-button" title="Change the tables" :disabled="fill.running" @click="editing = customer">
              <Pencil :size="13" />
            </button>
            <button
              class="pill"
              title="Load the decisions again, for example after the assistant changed them"
              :disabled="fill.running || fill.reloading"
              @click="reloadFill"
            >
              <RotateCw :size="13" :class="{ spin: fill.reloading }" /> Reload
            </button>
            <button
              v-if="!referenceEmpty"
              class="pill"
              title="Run the fill again, after a new dump or a changed reference"
              :disabled="fill.running || Boolean(customer.problem)"
              @click="runAgain"
            >
              <RefreshCw :size="13" /> Run again
            </button>
            <button class="pill active" :disabled="fill.running" @click="editing = 'new'"><Plus :size="13" /> Add customer</button>
          </template>
        </div>

        <div class="meta">
          <span v-for="table in theaterSourceTables(customer.source)" :key="table" class="mono muted">{{ table }}</span>
          <span class="muted">{{ customer.ranAt ? `Run ${customer.ranAt} (UTC)` : "Not run yet" }}</span>
        </div>
        <p v-if="customer.problem" class="warn">{{ customer.problem }}</p>
        <p v-if="referenceEmpty" class="warn">
          The reference has no FFA numbers, so the fill can't run. Add its sources on the
          <button class="link" @click="state.page = 'reference'">Reference</button> page.
        </p>
        <p v-if="runError" class="error">{{ runError }}</p>

        <div class="counts">
          <div class="count">
            <span class="count-value">{{ customer.counts.theaters.toLocaleString() }}</span>
            <span class="muted">theaters</span>
          </div>
          <div class="count">
            <span class="count-value">{{ customer.counts.hasNumber.toLocaleString() }}</span>
            <span class="muted">have a number</span>
          </div>
          <div class="count">
            <span class="count-value">{{ customer.counts.auto.toLocaleString() }}</span>
            <span class="muted">filled automatically</span>
          </div>
          <div class="count">
            <span class="count-value">{{ customer.counts.review.toLocaleString() }}</span>
            <span class="muted">to review</span>
          </div>
          <div class="count">
            <span class="count-value">{{ customer.counts.none.toLocaleString() }}</span>
            <span class="muted">no match</span>
          </div>
          <div class="count">
            <span class="count-value" :class="{ warn: customer.counts.differs }">{{ customer.counts.differs.toLocaleString() }}</span>
            <span class="muted">differ</span>
          </div>
          <div v-if="customer.counts.closed" class="count">
            <span class="count-value">{{ customer.counts.closed.toLocaleString() }}</span>
            <span class="muted">closed, left alone</span>
          </div>
        </div>

        <p v-if="customer.check.known" class="check">
          Of {{ customer.check.known.toLocaleString() }} theaters that already have a number, the matcher would have set
          {{ customer.check.correct.toLocaleString() }} correctly and
          <span :class="{ warn: customer.check.wrong }">{{ customer.check.wrong.toLocaleString() }} wrongly</span>, and left
          {{ customer.check.undecided.toLocaleString() }} to the review or without a match.
          <button v-if="customer.check.wrong" class="link" @click="showDiffers">See them under Differ.</button>
        </p>
        <p v-else-if="customer.ranAt" class="check muted">
          No theater has a number yet, so the matcher can't be checked on this customer.
        </p>
        <p v-if="customer.counts.accepted || customer.counts.rejected || customer.counts.obsolete" class="muted note">
          Decisions: {{ customer.counts.accepted.toLocaleString() }} accepted, {{ customer.counts.rejected.toLocaleString() }}
          rejected.
          <template v-if="customer.counts.obsolete">
            {{ customer.counts.obsolete.toLocaleString() }} are for theaters that have a number now, or that the last run
            didn't read, or assessments of theaters that no longer differ; they have no effect.
          </template>
        </p>
        <div v-if="assistantOpen" class="assistant-line">
          <span class="warn">{{ assistantText }}</span>
          <template v-if="confirmingAll">
            <button class="pill active" @click="confirmAll">
              <Check :size="13" /> Confirm all {{ assistantOpen.toLocaleString() }}
            </button>
            <button class="pill" @click="confirmingAll = false">Cancel</button>
          </template>
          <template v-else>
            <button class="link" @click="showAssistant">Show them</button>
            <button class="pill" :disabled="fill.running" @click="confirmingAll = true"><Check :size="13" /> Confirm all</button>
          </template>
        </div>
        <p v-if="confirmError" class="error">{{ confirmError }}</p>
      </section>

      <section class="card">
        <div class="card-header wrap">
          <div class="segmented tabs">
            <button
              v-for="option in tabs"
              :key="option.status"
              :class="{ active: fill.tab === option.status }"
              @click="openTab(option.status)"
            >
              {{ option.label }}
              <span class="tab-count">{{ (customer.counts[option.count] ?? 0).toLocaleString() }}</span>
            </button>
          </div>
          <span class="spacer" />
          <div v-if="scopes.length" class="segmented">
            <button v-for="option in scopes" :key="option.value" :class="{ active: scope === option.value }" @click="scope = option.value">
              {{ option.label }}
            </button>
          </div>
          <input v-model="filter" class="filter" placeholder="Filter by name, town, or number" spellcheck="false" />
        </div>
        <p class="muted note tab-note">{{ tab.note }}</p>
        <p v-if="cutOff" class="warn note">
          The list is cut off at the first {{ ROW_LIMIT.toLocaleString() }} theaters by ID, so the filter only searches
          those.
        </p>

        <p v-if="!rows" class="muted">Loading…</p>
        <p v-else-if="!rows.length" class="muted">No theaters.</p>
        <p v-else-if="!shown.length" class="muted">Nothing matches the filter.</p>

        <ul v-else-if="fill.tab === 'review'" class="reviews">
          <FillReviewItem v-for="row in visible" :key="row.theaterId" :row="row" :customer="customer.customer" />
        </ul>

        <div v-else class="scroll">
          <table class="list">
            <thead>
              <tr>
                <th>Theater</th>
                <th>Address</th>
                <th v-if="fill.tab !== 'none'" class="number">FFA</th>
                <th v-if="fill.tab === 'auto'">From</th>
                <th v-if="fill.tab === 'differs' || fill.tab === 'closed'">Why</th>
                <th v-if="fill.tab === 'differs'">Assessment</th>
                <th v-if="fill.tab === 'auto' || fill.tab === 'none'" />
              </tr>
            </thead>
            <tbody>
              <tr v-for="row in visible" :key="row.theaterId" :class="{ decided: row.decision, current: fill.details?.theaterId === row.theaterId }">
                <td>
                  <div class="strong">{{ row.name || "no name" }}</div>
                  <div class="theater-id">
                    <span class="mono muted">ID {{ row.theaterId }}</span>
                    <button class="icon-button small" title="Details" @click="openFillDetails(row.theaterId)">
                      <Info :size="12" />
                    </button>
                  </div>
                </td>
                <td>{{ address(row) }}</td>
                <td v-if="fill.tab === 'auto'" class="number mono ffa" :class="{ rejected: row.decision?.kind === 'reject' }">
                  {{ row.proposedFfa }}
                </td>
                <td v-else-if="fill.tab === 'closed'" class="number mono ffa">{{ row.currentFfa ?? "" }}</td>
                <td v-else-if="fill.tab !== 'none'" class="number mono ffa">{{ row.currentFfa ?? "not a number" }}</td>
                <td v-if="fill.tab === 'auto'" class="muted from">
                  <template v-if="origin(row)">
                    {{ origin(row).source }} <span class="mono">{{ origin(row).id }}</span>: {{ origin(row).name }},
                    {{ address(origin(row)) }}
                  </template>
                </td>
                <td v-if="fill.tab === 'differs' || fill.tab === 'closed'" class="muted reason">{{ row.reason }}</td>
                <td v-if="fill.tab === 'differs'" class="assessment">
                  <div v-if="row.assessment" class="assessed">
                    <span class="tag" :class="{ open: assessmentOpen(row) }">{{ assessedBy(row.assessment) }}</span>
                    <span class="strong">{{ verdictText(row.assessment) }}</span>
                    <span v-if="row.assessment.note" class="muted">{{ row.assessment.note }}</span>
                  </div>
                  <div class="actions">
                    <div class="segmented">
                      <button
                        v-for="option in verdicts"
                        :key="option.verdict"
                        :class="{ active: row.assessment?.verdict === option.verdict }"
                        :disabled="busyRows.has(row.theaterId)"
                        @click="assess(row, option.verdict)"
                      >
                        {{ option.label }}
                      </button>
                    </div>
                    <button v-if="assessmentOpen(row)" class="pill" :disabled="busyRows.has(row.theaterId)" @click="confirmRow(row)">
                      <Check :size="13" /> Confirm
                    </button>
                    <button
                      v-if="row.assessment"
                      class="icon-button"
                      title="Clear the assessment"
                      :disabled="busyRows.has(row.theaterId)"
                      @click="assess(row, null)"
                    >
                      <Undo2 :size="13" />
                    </button>
                  </div>
                  <p v-if="rowErrors.has(row.theaterId)" class="error">{{ rowErrors.get(row.theaterId) }}</p>
                </td>
                <td v-if="fill.tab === 'auto' || fill.tab === 'none'" class="action">
                  <div class="actions">
                    <template v-if="row.decision">
                      <span class="strong">{{ decisionText(row) }}</span>
                      <button class="pill" :disabled="busyRows.has(row.theaterId)" @click="decide(row, { kind: 'clear' })">
                        <Undo2 :size="13" /> Undo
                      </button>
                    </template>
                    <button
                      v-else-if="fill.tab === 'auto'"
                      class="pill"
                      :disabled="busyRows.has(row.theaterId)"
                      @click="decide(row, { kind: 'reject' })"
                    >
                      Reject
                    </button>
                    <FillNumberField
                      v-else
                      :disabled="busyRows.has(row.theaterId)"
                      @accept="(ffaNr) => decide(row, { kind: 'accept', ffaNr })"
                    />
                  </div>
                  <p v-if="rowErrors.has(row.theaterId)" class="error">{{ rowErrors.get(row.theaterId) }}</p>
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <p v-if="rows && shown.length > visible.length" class="more">
          <span class="muted">Showing {{ visible.length.toLocaleString() }} of {{ shown.length.toLocaleString() }}.</span>
          <button class="pill" @click="drawn += STEP">Show {{ Math.min(STEP, shown.length - visible.length) }} more</button>
          <button class="pill" @click="drawn = shown.length">Show all</button>
        </p>
      </section>

      <FillExport :customer="customer" />
    </template>

    <FillCustomerDialog v-if="editing" :customer="editing === 'new' ? null : editing" @close="editing = null" />
  </div>
  <FillDetailsDialog v-if="fill.details" :docked="docked" :class="{ side: docked }" />
  </div>
</template>

<style scoped>
.more {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 12px;
}

.fill-page {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}

.fill {
  display: grid;
  flex: 0 1 1100px;
  gap: 12px;
  max-width: 1100px;
  min-width: 0;
}

.fill-page :deep(.side) {
  flex: 1 0 440px;
  max-width: 720px;
  min-width: 0;
}

tr.current td {
  background: var(--band);
}

h1 {
  margin: 0 0 4px;
  font-size: 18px;
  font-weight: 500;
}

p {
  margin: 0;
}

.steps {
  margin: 0;
  padding-left: 20px;
}

.steps li + li {
  margin-top: 4px;
}

.empty-actions {
  margin-top: 12px;
}

.card-header.wrap {
  flex-wrap: wrap;
}

select {
  height: 28px;
  min-width: 140px;
  padding: 0 8px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
  background: var(--panel);
}

.meta {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 14px;
  margin-bottom: 8px;
  overflow-wrap: anywhere;
}

.meta .mono {
  font-size: 11.5px;
}

.warn {
  color: var(--warn);
}

p.warn,
p.error {
  margin-bottom: 8px;
  overflow-wrap: anywhere;
}

.error {
  color: var(--bad);
  font-size: 12px;
}

.link {
  padding: 0;
  border: 0;
  background: none;
  color: inherit;
  text-decoration: underline;
}

.counts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(88px, 1fr));
  gap: 8px;
}

.count {
  display: grid;
  align-content: start;
  padding: 8px 12px;
  border-radius: 8px;
  background: var(--band);
}

.count-value {
  font-size: 18px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
}

.check {
  margin-top: 10px;
}

.note {
  font-size: 12px;
}

.check + .note {
  margin-top: 4px;
}

.tabs {
  flex-wrap: wrap;
}

.tab-count {
  color: var(--text-3);
  font-variant-numeric: tabular-nums;
}

.filter {
  width: min(260px, 100%);
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--border);
  border-radius: var(--radius);
}

.filter:focus {
  outline: none;
  border-color: var(--focus);
}

.tab-note {
  margin-bottom: 6px;
}

.reviews {
  display: grid;
  margin: 0;
  padding: 0;
  list-style: none;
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
  padding: 5px 8px;
  border-bottom: 1px solid var(--border);
  text-align: left;
  vertical-align: top;
}

.list th {
  color: var(--text-2);
  font-size: 12px;
  font-weight: 500;
}

.list tbody tr:last-child td {
  border-bottom: 0;
}

.list th.number,
.list td.number {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.strong {
  font-weight: 500;
}

.ffa {
  font-weight: 500;
}

.theater-id {
  display: flex;
  align-items: center;
  gap: 6px;
}

.icon-button.small {
  width: 22px;
  height: 22px;
}

.rejected {
  color: var(--text-3);
  text-decoration: line-through;
}

.reason,
.from {
  font-size: 12px;
  overflow-wrap: anywhere;
}

.action {
  width: 1%;
}

.actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 8px;
  white-space: nowrap;
}

.action .error {
  max-width: 260px;
  margin: 4px 0 0;
  overflow-wrap: anywhere;
}

.assistant-line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 8px;
  padding: 6px 10px;
  border-radius: var(--radius);
  background: var(--warn-band);
}

.assistant-line .warn {
  flex: 1;
  min-width: 240px;
}

.assessment {
  min-width: 280px;
  font-size: 12px;
}

.assessed {
  display: grid;
  justify-items: start;
  gap: 2px;
  margin-bottom: 6px;
  overflow-wrap: anywhere;
}

.assessment .actions {
  justify-content: flex-start;
}

.assessment .error {
  margin: 4px 0 0;
  overflow-wrap: anywhere;
}
</style>
