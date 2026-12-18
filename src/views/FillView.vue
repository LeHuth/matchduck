<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import {
  Check,
  ChevronDown,
  Ellipsis,
  Focus,
  Grid3x3,
  Info,
  Package,
  Pencil,
  Plus,
  RefreshCw,
  RotateCw,
  Save,
  Share2,
  Trash2,
  Undo2,
} from "lucide-vue-next";
import TeamPanel from "../components/TeamPanel.vue";
import ActionMenu from "../components/ActionMenu.vue";
import FillCustomerDialog from "../components/FillCustomerDialog.vue";
import FillDetailsDialog from "../components/FillDetailsDialog.vue";
import FillExport from "../components/FillExport.vue";
import FillMatrixDialog from "../components/FillMatrixDialog.vue";
import FillNumberField from "../components/FillNumberField.vue";
import FillDifferItem from "../components/FillDifferItem.vue";
import FillReviewItem from "../components/FillReviewItem.vue";
import InfoPopover from "../components/InfoPopover.vue";
import SelectMenu from "../components/SelectMenu.vue";
import { ROW_LIMIT } from "../api";
import { pickDirectory } from "../pickFiles";
import {
  openReview,
  skippedReview,
  assistantReview,
  confirmFill,
  createPackage,
  decideFill,
  errorMessage,
  openFillDetails,
  openFillFocus,
  openFillTab,
  refreshFill,
  refreshReference,
  reloadFill,
  removeFillCustomer,
  runFill,
  saveDecisions,
  selectFillCustomer,
  selectedFillCustomer,
  state,
  theaterSourceTables,
} from "../store";
import type { Written } from "../store";
import type {
  FillCounts,
  FillCustomer,
  FillDecision,
  FillRow,
  FillStatus,
  MenuItem,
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
      "The customer's number disagrees with the reference, or isn't a number. Highlighted fields differ from the " +
      "customer's record. Say whose number looks right; matchduck never changes it, the customer's database has to. " +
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

/** Which rows of the review or the differences to show. */
type Scope = "all" | "open" | "decided" | "assistant";

/** null: closed; "new": adding; otherwise the customer whose tables are edited. */
const editing = ref<FillCustomer | "new" | null>(null);
const addingToMatrix = ref(false);
const confirmingRemove = ref(false);
const confirmingAll = ref(false);
const confirmError = ref<string | null>(null);
const scope = ref<Scope>("all");
const runError = ref<string | null>(null);
/** The package or decisions file that a button just wrote for the selected customer. */
const written = ref<(Written & { what: "package" | "decisions" }) | null>(null);
const filter = ref("");
const rowErrors = reactive(new Map<string, string>());
const busyRows = reactive(new Set<string>());

const fill = state.fill;
const customer = selectedFillCustomer;
const referenceEmpty = computed(() => !state.reference.numbers.total);
const rows = computed(() => fill.rows[fill.tab] ?? null);
const cutOff = computed(() => (rows.value?.length ?? 0) >= ROW_LIMIT);

function matches(row: FillRow, needle: string): boolean {
  const numbers = [row.currentFfa, row.proposedFfa, row.decision && row.decision.kind !== "reject" ? row.decision.ffaNr : null];
  return (
    [row.name, row.city].some((value) => value.toLowerCase().includes(needle)) ||
    [...numbers, ...row.candidates.map((candidate) => candidate.ffaNr)].some((number) => number !== null && String(number).includes(needle))
  );
}

/**
 * Where a row of the review or the differences stands: nobody decided it, a person decided it (or confirmed the
 * assistant's decision), or only the assistant decided or suggested it.
 */
function standing(row: FillRow): Exclude<Scope, "all"> {
  const decided = fill.tab === "differs" ? row.assessment : row.decision;
  if (!decided) return "open";
  return decided.by === "assistant" && !decided.confirmed ? "assistant" : "decided";
}

/** How many rows of the tab each scope holds, regardless of the text filter. */
const scopeCounts = computed(() => {
  const counts = { open: 0, decided: 0, assistant: 0 };
  if (fill.tab === "review" || fill.tab === "differs") for (const row of rows.value ?? []) counts[standing(row)]++;
  return counts;
});

const scopes = computed<{ value: Scope; label: string; count?: number }[]>(() => {
  const { open, decided, assistant } = scopeCounts.value;
  if (fill.tab === "review")
    return [
      { value: "all", label: "All" },
      { value: "open", label: "Open", count: open },
      { value: "decided", label: "Decided", count: decided },
      { value: "assistant", label: "By the assistant", count: assistant },
    ];
  if (fill.tab === "differs") return [{ value: "all", label: "All" }, { value: "open", label: "Not assessed" }, { value: "assistant", label: "By the assistant" }];
  return [];
});

function inScope(row: FillRow): boolean {
  if (scope.value === "all" || !scopes.value.length) return true;
  return standing(row) === scope.value;
}

const shown = computed(() => {
  const needle = filter.value.trim().toLowerCase();
  return (rows.value ?? []).filter((row) => inScope(row) && (!needle || matches(row, needle)));
});

/** The review theaters the focus screen steps through. */
const focusCount = computed(() => openReview.value.length);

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
  const confirmText = parts.length ? `The assistant ${parts.join(" and ")} that no person has confirmed yet.` : "";
  const suggestText = counts.assistantSuggestions
    ? `It suggests numbers for ${plural(counts.assistantSuggestions, "theater", "theaters")} that only a person can accept.`
    : "";
  return [confirmText, suggestText].filter(Boolean).join(" ");
});

const town = (postalCode: string, city: string) => [postalCode, city].filter(Boolean).join(" ");
const address = (row: { street: string; postalCode: string; city: string }) =>
  [row.street, town(row.postalCode, row.city)].filter(Boolean).join(", ");
const origin = (row: FillRow) => row.candidates.find((candidate) => candidate.ffaNr === row.proposedFfa) ?? row.candidates[0];
function decisionText(row: FillRow) {
  if (row.decision?.kind === "accept") return `Accepted ${row.decision.ffaNr}`;
  if (row.decision?.kind === "suggest") return `Suggests ${row.decision.ffaNr}`;
  return row.status === "auto" ? "Rejected" : "Left without a number";
}

async function onRow(row: FillRow, work: () => Promise<string | null>) {
  busyRows.add(row.theaterId);
  const error = await work();
  if (error) rowErrors.set(row.theaterId, error);
  else rowErrors.delete(row.theaterId);
  busyRows.delete(row.theaterId);
}

const decide = (row: FillRow, decision: FillDecision | { kind: "clear" }) => onRow(row, () => decideFill(row.theaterId, decision));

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
  const counts = customer.value?.counts;
  openTab(counts?.assistantDecisions || counts?.assistantSuggestions ? "review" : "differs", "assistant");
}

async function runAgain() {
  if (!customer.value) return;
  runError.value = await runFill(customer.value.customer, customer.value.source);
}

async function writeFile(what: "package" | "decisions") {
  const directory = await pickDirectory(
    what === "package"
      ? "Folder to save the customer package in, as seen by the dev server:"
      : "Folder to save the decisions file in, as seen by the dev server:",
  );
  if (!directory) return;
  written.value = { what, ...(await (what === "package" ? createPackage(directory) : saveDecisions(directory))) };
}

const shareItems = computed<MenuItem[]>(() => {
  const noRun = fill.running || !customer.value?.ranAt;
  return [
    {
      label: "Create package",
      icon: Package,
      title: "Save the customer's tables and decisions as one file, for the person who fills this customer",
      disabled: noRun || state.teamWorking,
      action: () => void writeFile("package"),
    },
    {
      label: "Save decisions",
      icon: Save,
      title: "Save the customer's decisions as one file; every export saves it too",
      disabled: noRun || state.teamWorking,
      action: () => void writeFile("decisions"),
    },
    {
      label: "Add to matrix",
      icon: Grid3x3,
      title: "Pair the theaters with SHARC cinemas by the numbers they have and the ones the fill sets",
      disabled: noRun,
      action: () => (addingToMatrix.value = true),
    },
  ];
});

const moreItems = computed<MenuItem[]>(() => [
  {
    label: "Reload decisions",
    icon: RotateCw,
    title: "Load the decisions again, for example after the assistant changed them",
    disabled: fill.running || fill.reloading,
    action: () => void reloadFill(),
  },
  { label: "Change tables", icon: Pencil, disabled: fill.running, action: () => (editing.value = customer.value) },
  { label: "Add customer", icon: Plus, disabled: fill.running, action: () => (editing.value = "new") },
  {
    label: "Remove customer",
    icon: Trash2,
    disabled: fill.running,
    danger: true,
    separated: true,
    action: () => (confirmingRemove.value = true),
  },
]);

async function remove() {
  confirmingRemove.value = false;
  if (customer.value) await removeFillCustomer(customer.value.customer);
}

watch(
  () => fill.selected,
  () => {
    rowErrors.clear();
    written.value = null;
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
    <TeamPanel :customer="fill.selected" />

    <section v-if="state.brokenFile?.kind === 'fill' && !fill.customers.length" class="card">
      <div class="card-header">
        <span class="card-title">Your decisions can't be read</span>
      </div>
      <p>
        The customers and their decisions show again once the newest backup is back: click
        <strong>Restore the newest backup</strong> above. matchduck keeps the broken file.
      </p>
    </section>

    <section v-else-if="!fill.customers.length" class="card">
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
      <p class="muted empty-actions">
        If you were sent a customer package, open it instead: click <strong>matchduck</strong> at the top, and then
        <strong>Open a file</strong>. Open the reference file first.
      </p>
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
          <SelectMenu
            class="customer-select"
            :model-value="fill.selected"
            :options="fill.customers.map((known) => ({ value: known.customer, label: known.customer }))"
            :disabled="fill.running"
            label="Customer"
            @update:model-value="selectFillCustomer"
          />
          <InfoPopover v-slot="{ close }" :label="`About ${customer.customer} and its run`">
            <dl class="about">
              <dt>Tables</dt>
              <dd v-for="table in theaterSourceTables(customer.source)" :key="table" class="mono">{{ table }}</dd>
              <dt>Last run</dt>
              <dd>{{ customer.ranAt ? `${customer.ranAt} (UTC)` : "Not run yet" }}</dd>
              <template v-if="customer.ranAt">
                <dt>Matcher check</dt>
                <dd v-if="customer.check.known">
                  Of {{ customer.check.known.toLocaleString() }} theaters that already have a number, the matcher would
                  have set {{ customer.check.correct.toLocaleString() }} to the number they have and
                  <span :class="{ warn: customer.check.wrong }">{{ customer.check.wrong.toLocaleString() }} to another number</span>,
                  and left {{ customer.check.undecided.toLocaleString() }} to the review or without a match.
                  <button v-if="customer.check.wrong" class="link" @click="(close(), showDiffers())">See them under Differ.</button>
                </dd>
                <dd v-else>No theater has a number yet, so the matcher can't be checked on this customer.</dd>
              </template>
              <template v-if="customer.counts.accepted || customer.counts.rejected || customer.counts.obsolete">
                <dt>Decisions</dt>
                <dd>
                  {{ customer.counts.accepted.toLocaleString() }} accepted, {{ customer.counts.rejected.toLocaleString() }}
                  rejected.
                  <template v-if="customer.counts.obsolete">
                    {{ customer.counts.obsolete.toLocaleString() }} are for theaters that have a number now, or that the
                    last run didn't read, or assessments of theaters that no longer differ; they have no effect.
                  </template>
                </dd>
              </template>
            </dl>
          </InfoPopover>
          <span class="muted">{{ customer.counts.theaters.toLocaleString() }} theaters</span>
          <span class="spacer" />
          <template v-if="confirmingRemove">
            <button class="pill danger" @click="remove">Remove {{ customer.customer }} and its decisions</button>
            <button class="pill" @click="confirmingRemove = false">Cancel</button>
          </template>
          <template v-else>
            <ActionMenu :items="shareItems" label="Share">
              <Share2 :size="13" /> Share <ChevronDown :size="13" />
            </ActionMenu>
            <button
              v-if="!referenceEmpty"
              class="pill"
              title="Run the fill again, after a new dump or a changed reference"
              :disabled="fill.running || Boolean(customer.problem)"
              @click="runAgain"
            >
              <RefreshCw :size="13" /> Run again
            </button>
            <ActionMenu :items="moreItems" label="More actions" icon-only>
              <Ellipsis :size="13" />
            </ActionMenu>
          </template>
        </div>

        <p v-if="!customer.ranAt" class="muted">Not run yet.</p>
        <p v-if="customer.problem" class="warn">{{ customer.problem }}</p>
        <p v-else-if="customer.outdated && !referenceEmpty" class="warn">
          The reference changed after this run, so the counts, the review, and the export are from the old reference.
          <button class="link" :disabled="fill.running" @click="runAgain">Run again.</button>
        </p>
        <p v-if="referenceEmpty" class="warn">
          The reference has no FFA numbers, so the fill can't run. Add its sources on the
          <button class="link" @click="state.page = 'reference'">Reference</button> page.
        </p>
        <p v-if="runError" class="error">{{ runError }}</p>
        <p v-if="written?.error" class="error">{{ written.error }}</p>
        <div v-else-if="written?.file" class="written">
          <div class="strong">Saved</div>
          <div class="mono path">{{ written.file }}</div>
          <p class="muted">
            {{ written.detail }}
            <template v-if="written.what === 'package'">
              Send it, with the reference file, to the person who fills {{ customer.customer }}.
            </template>
            <template v-else>To bring the decisions back, open the file with <strong>Open a file</strong> on the start page.</template>
          </p>
        </div>

        <div v-if="assistantOpen || customer.counts.assistantSuggestions" class="assistant-line">
          <span class="warn">{{ assistantText }}</span>
          <template v-if="confirmingAll">
            <button class="pill active" @click="confirmAll">
              <Check :size="13" /> Confirm all {{ assistantOpen.toLocaleString() }}
            </button>
            <button class="pill" @click="confirmingAll = false">Cancel</button>
          </template>
          <template v-else>
            <button class="link" @click="showAssistant">Show them</button>
            <button v-if="assistantOpen" class="pill" :disabled="fill.running" @click="confirmingAll = true">
              <Check :size="13" /> Confirm all
            </button>
          </template>
        </div>
        <p v-if="confirmError" class="error">{{ confirmError }}</p>

        <div class="card-header wrap list-header">
          <div class="segmented tabs">
            <button
              v-for="option in tabs"
              :key="option.status"
              :class="{ active: fill.tab === option.status }"
              :title="option.note"
              @click="openTab(option.status)"
            >
              {{ option.label }}
              <span class="tab-count" :class="{ warn: option.status === 'differs' && customer.counts.differs }">
                {{ (customer.counts[option.count] ?? 0).toLocaleString() }}
              </span>
            </button>
          </div>
          <span class="spacer" />
          <button
            v-if="fill.tab === 'review'"
            class="pill active"
            title="Decide the open theaters one at a time, in the whole window"
            :disabled="!focusCount || fill.running"
            @click="openFillFocus()"
          >
            <Focus :size="13" /> Focus mode {{ focusCount.toLocaleString() }}
          </button>
          <button
            v-if="fill.tab === 'review' && skippedReview.length"
            class="pill"
            :disabled="fill.running"
            @click="openFillFocus('skipped')"
          >
            Review skipped ({{ skippedReview.length.toLocaleString() }})
          </button>
          <button
            v-if="fill.tab === 'review' && assistantReview.length"
            class="pill"
            title="Go through the assistant's decisions and suggestions that no person confirmed yet, one at a time"
            :disabled="fill.running"
            @click="openFillFocus('assistant')"
          >
            Review the assistant's ({{ assistantReview.length.toLocaleString() }})
          </button>
          <div v-if="scopes.length" class="segmented">
            <button v-for="option in scopes" :key="option.value" :class="{ active: scope === option.value }" @click="scope = option.value">
              {{ option.label }}
              <span v-if="option.count !== undefined" class="tab-count">{{ option.count.toLocaleString() }}</span>
            </button>
          </div>
          <input v-model="filter" class="filter" placeholder="Filter by name, town, or number" spellcheck="false" />
        </div>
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

        <ul v-else-if="fill.tab === 'differs'" class="reviews">
          <FillDifferItem v-for="row in visible" :key="row.theaterId" :row="row" :customer="customer.customer" />
        </ul>

        <div v-else class="scroll">
          <table class="list">
            <thead>
              <tr>
                <th>Theater</th>
                <th>Address</th>
                <th v-if="fill.tab !== 'none'" class="number">FFA</th>
                <th v-if="fill.tab === 'auto'">From</th>
                <th v-if="fill.tab === 'closed'">Why</th>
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
                <td v-if="fill.tab === 'closed'" class="muted reason">{{ row.reason }}</td>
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
    <FillMatrixDialog v-if="addingToMatrix && customer" :customer="customer.customer" @close="addingToMatrix = false" />
  </div>
  <FillDetailsDialog v-if="fill.details" :docked="docked" :class="{ side: docked }" />
  </div>
</template>

<style scoped>
.more {
  display: flex;
  align-items: center;
  gap: var(--space-xs);
  margin-top: var(--space-sm);
}

.fill-page {
  display: flex;
  align-items: flex-start;
  gap: var(--space-sm);
}

.fill {
  display: grid;
  flex: 0 1 1100px;
  gap: var(--space-sm);
  max-width: 1100px;
  min-width: 0;
}

.fill-page :deep(.side) {
  flex: 1 0 440px;
  max-width: 720px;
  min-width: 0;
}

tr.current td {
  background: var(--surface-2);
}

h1 {
  margin: 0 0 var(--space-xxs);
  font-size: var(--text-card-title);
  letter-spacing: -0.4px;
  font-weight: 500;
}

p {
  margin: 0;
}

.steps {
  margin: 0;
  padding-left: var(--space-lg);
}

.steps li + li {
  margin-top: var(--space-xxs);
}

.empty-actions {
  margin-top: var(--space-sm);
}

.card-header.wrap {
  flex-wrap: wrap;
}

.customer-select {
  min-width: 140px;
}

.about {
  display: grid;
  gap: var(--space-xxs);
  margin: 0;
}

.about dt {
  color: var(--ink-tertiary);
  font-size: var(--text-caption);
  font-weight: 500;
  letter-spacing: 0.4px;
}

.about dt:not(:first-child) {
  margin-top: var(--space-xs);
}

.about dd {
  margin: 0;
  overflow-wrap: anywhere;
}

.warn {
  color: var(--warn);
}

p.warn,
p.error {
  margin-bottom: var(--space-xs);
  overflow-wrap: anywhere;
}

.error {
  color: var(--bad);
  font-size: var(--text-caption);
}

.link {
  padding: 0;
  border: 0;
  background: none;
  color: inherit;
  text-decoration: underline;
}


.note {
  font-size: var(--text-caption);
}

.tabs {
  flex-wrap: wrap;
}

.tab-count {
  color: var(--ink-tertiary);
  font-variant-numeric: tabular-nums;
}

.tab-count.warn {
  color: var(--warn);
}

.filter {
  width: min(260px, 100%);
  height: var(--control-height);
  padding: 0 var(--space-sm);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-md);
}

.filter:focus {
  outline: none;
  border-color: var(--hairline-strong);
}

.list-header {
  margin-top: var(--space-sm);
}

/* As tall as the toggles beside them, which are 6px taller than a control. */
.list-header .pill,
.list-header .filter {
  align-self: stretch;
  height: auto;
  min-height: var(--control-height);
}

/* Theaters as zebra bands from edge to edge of the card, in place of cards. The boxes inside are white
   with a hairline on every band, so they look the same on white and on grey. */
.reviews {
  display: grid;
  margin: 0 calc(-1 * var(--space-md));
  padding: 0;
  list-style: none;
}

.reviews :deep(.item-card) {
  padding: var(--space-sm) var(--space-md);
  border: 0;
  border-radius: 0;
}

.reviews :deep(.item-card:nth-child(even)) {
  background: var(--surface-2);
}

.reviews :deep(.item-card .side:not(.right, .wrong)),
.reviews :deep(.item-card .item-note) {
  border: 1px solid var(--hairline);
  background: var(--surface-1);
}

.reviews :deep(.item-card .side.own:not(.right)) {
  border-color: var(--hairline-strong);
}

.reviews :deep(.item-card.current) {
  box-shadow: inset 3px 0 0 var(--primary);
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
}

.list th {
  color: var(--ink-subtle);
  font-size: var(--text-caption);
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
  gap: var(--space-xs);
}

.icon-button.small {
  width: 24px;
  height: 24px;
}

.rejected {
  color: var(--ink-tertiary);
  text-decoration: line-through;
}

.reason,
.from {
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

.action {
  width: 1%;
}

.actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-xs);
  white-space: nowrap;
}

.action .error {
  max-width: 260px;
  margin: var(--space-xxs) 0 0;
  overflow-wrap: anywhere;
}

.assistant-line {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-xs);
  margin-top: var(--space-xs);
  padding: var(--space-xs) var(--space-sm);
  border-radius: var(--radius-md);
  background: var(--warn-band);
}

.assistant-line .warn {
  flex: 1;
  min-width: 240px;
}

.written {
  display: grid;
  gap: var(--space-xxs);
  margin-bottom: var(--space-xs);
  padding: var(--space-xs) var(--space-sm);
  border-radius: var(--radius-md);
  background: var(--surface-2);
}

.written .path {
  overflow-wrap: anywhere;
}

.written p {
  font-size: var(--text-caption);
}
</style>
