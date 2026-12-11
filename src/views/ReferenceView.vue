<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { Check, ChevronDown, ChevronRight, Pencil, Plus, RefreshCw, Save, Trash2 } from "lucide-vue-next";
import ReferenceIssueDialog from "../components/ReferenceIssueDialog.vue";
import ReferenceIssueItem from "../components/ReferenceIssueItem.vue";
import ReferenceSourceDialog from "../components/ReferenceSourceDialog.vue";
import {
  confirmReferenceAssessments,
  errorMessage,
  rebuildReference,
  refreshReference,
  reloadReferenceSource,
  removeReferenceSource,
  saveReferenceFile,
  state,
  theaterSourceTables,
} from "../store";
import type { Written } from "../store";
import { pickDirectory } from "../pickFiles";
import type { ReferenceIssue, ReferenceIssueKind, ReferenceSource, ReferenceSourceSummary } from "../types";

/** Groups longer than this start collapsed. */
const COLLAPSE_OVER = 20;

const groups: { kind: ReferenceIssueKind; title: string; explanation: string }[] = [
  {
    kind: "numberDisputed",
    title: "Same number, different cinemas",
    explanation: "Two sources give the number to cinemas whose name and address don't agree.",
  },
  {
    kind: "cinemaDisputed",
    title: "Same cinema, different numbers",
    explanation: "Name and address agree, but each source gives the cinema another number.",
  },
  {
    kind: "numberReused",
    title: "Number used twice in one source",
    explanation: "One source gives the number to two cinemas that aren't the same.",
  },
  {
    kind: "unusualNumber",
    title: "Unusual numbers",
    explanation: "Neither 4 nor 7 digits, often a typing error or a hall number. They stay in the reference.",
  },
  {
    kind: "invalidNumber",
    title: "Values that aren't numbers",
    explanation: "The row isn't in the reference until the value is corrected in the source.",
  },
];

/** null: closed; "new": adding; otherwise the source being edited. */
const editing = ref<ReferenceSource | "new" | null>(null);
const confirming = ref<string | null>(null);
const filter = ref("");
/** Which differences the list shows. */
const show = ref<"open" | "assistant" | "settled">("open");
const confirmingAll = ref(false);
const expanded = reactive(new Set<ReferenceIssueKind>());
const written = ref<Written | null>(null);

const reference = computed(() => state.reference);
const busy = computed(() => state.changingReference);

function matches(issue: ReferenceIssue, needle: string): boolean {
  const sides = issue.b ? [issue.a, issue.b] : [issue.a];
  return (
    String(issue.ffaNr ?? "").includes(needle) ||
    sides.some((side) => [side.name, side.city, side.ffa].some((value) => value.toLowerCase().includes(needle)))
  );
}

const waiting = (issue: ReferenceIssue) => issue.assessment?.by === "assistant" && !issue.assessment.confirmed;
const views = computed(() => {
  const issues = reference.value.issues;
  return {
    open: issues.filter((issue) => !issue.settled),
    assistant: issues.filter((issue) => !issue.settled && waiting(issue)),
    settled: issues.filter((issue) => issue.settled),
  };
});

const issueGroups = computed(() => {
  const needle = filter.value.trim().toLowerCase();
  return groups
    .map((group) => {
      const all = views.value[show.value].filter((issue) => issue.kind === group.kind);
      const shown = needle ? all.filter((issue) => matches(issue, needle)) : all;
      const collapsed = shown.length > COLLAPSE_OVER && !expanded.has(group.kind);
      return { ...group, total: all.length, shown, collapsed };
    })
    .filter((group) => group.shown.length);
});

const reimported = (source: ReferenceSourceSummary) =>
  source.tables.flatMap(theaterSourceTables).filter((table) => state.reimportedTables.includes(table.toLowerCase()));

async function confirmAll() {
  confirmingAll.value = false;
  const error = await confirmReferenceAssessments(null);
  if (error) state.notice = error;
  else show.value = "settled";
}

function toggle(kind: ReferenceIssueKind) {
  if (expanded.has(kind)) expanded.delete(kind);
  else expanded.add(kind);
}

async function saveFile() {
  const directory = await pickDirectory("Folder to save the reference file in, as seen by the dev server:");
  if (directory) written.value = await saveReferenceFile(directory);
}

async function remove(name: string) {
  confirming.value = null;
  await removeReferenceSource(name);
}

onMounted(async () => {
  try {
    await refreshReference();
  } catch (error) {
    state.notice = errorMessage(error);
  }
});
</script>

<template>
  <div class="reference">
    <header>
      <h1>FFA reference</h1>
      <p class="muted">
        Every FFA number from SHARC and the master data, with the cinema each belongs to, and the places where the
        sources disagree. In SQL and Beekeeper, the view <code>ffa_reference</code> has one row per number.
      </p>
    </header>

    <section v-if="state.brokenFile?.kind === 'reference' && !reference.sources.length" class="card">
      <div class="card-header">
        <span class="card-title">The reference can't be read</span>
      </div>
      <p>Restore the newest backup with the button above. matchduck keeps the broken file.</p>
    </section>

    <section v-else-if="!reference.sources.length" class="card">
      <div class="card-header">
        <span class="card-title">No sources yet</span>
      </div>
      <p>
        The reference collects the FFA numbers we already know, so that matchduck can fill in the missing numbers of a
        customer's theaters by name and address.
      </p>
      <ol class="steps">
        <li>
          Import the SHARC export (<code>.xlsx</code>) and the master data, such as the TOBIS <code>Theater</code>,
          <code>Adresse</code>, and <code>Ort</code> dumps: click <strong>+</strong> next to <strong>Tables</strong>.
        </li>
        <li>Add each as a source: click <strong>Add source</strong> and pick its table.</li>
      </ol>
      <p class="muted empty-actions">
        If you were sent a reference file, open it instead: click <strong>matchduck</strong> at the top, and then
        <strong>Open a file</strong>.
      </p>
      <div class="empty-actions">
        <button class="pill active" :disabled="busy" @click="editing = 'new'"><Plus :size="13" /> Add source</button>
      </div>
    </section>

    <template v-else>
      <section class="card">
        <div class="card-header">
          <span class="card-title">Sources</span>
          <span class="spacer" />
          <button class="pill" :disabled="busy" title="Load every source again from its tables" @click="rebuildReference()">
            <RefreshCw :size="13" /> Reload all
          </button>
          <button
            class="pill"
            :disabled="busy || state.teamWorking"
            title="Save the sources' tables and the settled differences as one file, to send to everyone who fills customers"
            @click="saveFile"
          >
            <Save :size="13" /> Save reference file
          </button>
          <button class="pill active" :disabled="busy" @click="editing = 'new'"><Plus :size="13" /> Add source</button>
        </div>
        <p v-if="written?.error" class="error">{{ written.error }}</p>
        <div v-else-if="written?.file" class="written">
          <div class="strong">Saved</div>
          <div class="mono path">{{ written.file }}</div>
          <p class="muted">
            {{ written.detail }} Send it to everyone who fills customers. They open it with <strong>Open a file</strong>
            on the start page.
          </p>
        </div>
        <div class="scroll">
          <table class="list">
            <thead>
              <tr>
                <th>Source and tables</th>
                <th class="number">Cinemas</th>
                <th class="number">With number</th>
                <th class="number">Distinct numbers</th>
                <th>Loaded (UTC)</th>
                <th />
              </tr>
            </thead>
            <tbody>
              <template v-for="source in reference.sources" :key="source.name">
                <tr :class="{ 'has-notes': source.missingTables.length || reimported(source).length }">
                  <td>
                    <div class="strong">{{ source.name }}</div>
                    <div class="tables">
                      <span v-for="table in source.tables.flatMap(theaterSourceTables)" :key="table" class="mono muted">
                        {{ table }}
                      </span>
                    </div>
                  </td>
                  <td class="number">{{ source.cinemas.toLocaleString() }}</td>
                  <td class="number">{{ source.withNumber.toLocaleString() }}</td>
                  <td class="number">{{ source.distinctNumbers.toLocaleString() }}</td>
                  <td class="muted">{{ source.loadedAt ?? "not loaded" }}</td>
                  <td>
                    <div class="actions">
                      <template v-if="confirming === source.name">
                        <button class="pill danger" :disabled="busy" @click="remove(source.name)">Remove</button>
                        <button class="pill" @click="confirming = null">Cancel</button>
                      </template>
                      <template v-else>
                        <button class="icon-button" title="Edit" :disabled="busy" @click="editing = source">
                          <Pencil :size="13" />
                        </button>
                        <button
                          class="icon-button"
                          title="Reload from its tables"
                          :disabled="busy || Boolean(source.missingTables.length)"
                          @click="reloadReferenceSource(source)"
                        >
                          <RefreshCw :size="13" />
                        </button>
                        <button class="icon-button" title="Remove" :disabled="busy" @click="confirming = source.name">
                          <Trash2 :size="13" />
                        </button>
                      </template>
                    </div>
                  </td>
                </tr>
                <tr v-if="source.missingTables.length || reimported(source).length" class="notes">
                  <td colspan="6">
                    <p v-for="table in source.missingTables" :key="`missing ${table}`" class="warn">
                      The table <span class="mono">{{ table }}</span> was deleted;
                      {{ source.loadedAt ? `the rows are from ${source.loadedAt} (UTC).` : "the source has no rows." }}
                    </p>
                    <p v-for="table in reimported(source)" :key="`again ${table}`" class="warn">
                      <span class="mono">{{ table }}</span> was imported again after this source was loaded. Reload it to
                      read the new rows.
                    </p>
                  </td>
                </tr>
              </template>
            </tbody>
          </table>
        </div>
      </section>

      <section class="card">
        <div class="card-header">
          <span class="card-title">Numbers</span>
        </div>
        <div class="counts">
          <div class="count">
            <span class="count-value">{{ reference.numbers.total.toLocaleString() }}</span>
            <span class="muted">in total</span>
          </div>
          <div class="count">
            <span class="count-value">{{ reference.numbers.confirmed.toLocaleString() }}</span>
            <span class="muted">confirmed by two sources</span>
          </div>
          <div class="count">
            <span class="count-value">{{ reference.numbers.single.toLocaleString() }}</span>
            <span class="muted">from one source</span>
          </div>
          <div class="count">
            <span class="count-value" :class="{ warn: reference.numbers.disputed }">
              {{ reference.numbers.disputed.toLocaleString() }}
            </span>
            <span class="muted">disputed</span>
          </div>
        </div>
        <p class="muted note">
          A number is disputed when the sources give it to different cinemas, one source uses it twice, or one cinema
          has different numbers. Disputed numbers are never filled in automatically. To settle a difference, say below
          which source is right: the other source's row then leaves the reference, and the number is no longer disputed.
          Run the fills again afterwards.
        </p>
      </section>

      <section class="card">
        <div class="card-header">
          <span class="card-title">Differences</span>
          <span class="spacer" />
          <div v-if="reference.issues.length" class="segmented">
            <button :class="{ active: show === 'open' }" @click="show = 'open'">
              Open {{ views.open.length.toLocaleString() }}
            </button>
            <button
              :class="{ active: show === 'assistant' }"
              title="Differences that Claude assessed and no person confirmed yet"
              @click="show = 'assistant'"
            >
              By the assistant {{ views.assistant.length.toLocaleString() }}
            </button>
            <button :class="{ active: show === 'settled' }" @click="show = 'settled'">
              Settled {{ views.settled.length.toLocaleString() }}
            </button>
          </div>
          <input v-if="reference.issues.length" v-model="filter" class="filter" placeholder="Filter by name, town, or number" spellcheck="false" />
        </div>
        <p v-if="!reference.issues.length" class="muted">The sources agree.</p>
        <template v-else-if="show === 'assistant'">
          <p v-if="!views.assistant.length" class="muted">
            Nothing waits for you. To let Claude assess the open differences, connect Claude Code and ask it to work
            through the reference differences of matchduck.
          </p>
          <div v-else class="assistant-bar">
            <p class="muted">
              Claude's assessments change nothing until you confirm them. Read each note, then confirm it, remove it, or
              choose another verdict.
            </p>
            <template v-if="confirmingAll">
              <button class="pill active" :disabled="busy" @click="confirmAll">
                Confirm {{ views.assistant.length.toLocaleString() }}
              </button>
              <button class="pill" @click="confirmingAll = false">Cancel</button>
            </template>
            <button v-else class="pill" :disabled="busy" @click="confirmingAll = true"><Check :size="13" /> Confirm all</button>
          </div>
        </template>
        <p v-else-if="show === 'settled' && !views.settled.length" class="muted">No difference is settled yet.</p>
        <p v-if="views[show].length && !issueGroups.length" class="muted">Nothing matches the filter.</p>

        <div v-for="group in issueGroups" :key="group.kind" class="group">
          <div class="group-header">
            <button v-if="group.shown.length > COLLAPSE_OVER" class="toggle" @click="toggle(group.kind)">
              <ChevronRight v-if="group.collapsed" :size="14" />
              <ChevronDown v-else :size="14" />
              <h2>{{ group.title }}</h2>
            </button>
            <h2 v-else>{{ group.title }}</h2>
            <span class="muted">
              {{ filter.trim() ? `${group.shown.length.toLocaleString()} of ${group.total.toLocaleString()}` : group.total.toLocaleString() }}
            </span>
          </div>
          <p class="muted explanation">{{ group.explanation }}</p>

          <ul v-if="!group.collapsed" class="issues">
            <ReferenceIssueItem v-for="issue in group.shown" :key="issue.key" :issue="issue" />
          </ul>
        </div>
      </section>
    </template>

    <ReferenceSourceDialog
      v-if="editing"
      :source="editing === 'new' ? null : { name: editing.name, tables: editing.tables }"
      @close="editing = null"
    />
    <ReferenceIssueDialog v-if="state.referenceDetails" />
  </div>
</template>

<style scoped>
.reference {
  display: grid;
  gap: var(--space-sm);
  max-width: 1100px;
  min-width: 0;
}

h1 {
  margin: 0 0 var(--space-xxs);
  font-size: var(--text-card-title);
  letter-spacing: -0.4px;
  font-weight: 500;
}

h2 {
  margin: 0;
  font-size: var(--text-body-sm);
  font-weight: 500;
}

p {
  margin: 0;
}

.steps {
  margin: var(--space-xs) 0 0;
  padding-left: var(--space-lg);
}

.steps li + li {
  margin-top: var(--space-xxs);
}

.empty-actions {
  margin-top: var(--space-sm);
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

.list tbody tr:last-child td,
.list tr.has-notes td {
  border-bottom: 0;
}

.list tr.notes td {
  padding-top: 0;
}

.tables {
  display: grid;
  min-width: 160px;
  overflow-wrap: anywhere;
}

.tables .mono {
  font-size: var(--text-caption);
}

.number {
  text-align: right;
  font-variant-numeric: tabular-nums;
}

.list th.number,
.list td.number {
  text-align: right;
}

.strong {
  font-weight: 500;
}

.warn {
  color: var(--warn);
}

.notes p {
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-xs);
}


.note {
  margin-top: var(--space-sm);
  font-size: var(--text-caption);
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

.group {
  padding-top: var(--space-sm);
  border-top: 1px solid var(--hairline);
}

.group + .group {
  margin-top: var(--space-sm);
}

.group-header {
  display: flex;
  align-items: center;
  gap: var(--space-xs);
}

.toggle {
  display: inline-flex;
  align-items: center;
  gap: var(--space-xxs);
  margin-left: calc(-1 * var(--space-xxs));
  padding: 0 var(--space-xxs) 0 0;
  border: 0;
  background: none;
  color: var(--ink);
}

.toggle svg {
  color: var(--ink-subtle);
}

.explanation {
  font-size: var(--text-caption);
}

.issues {
  display: grid;
  gap: var(--space-sm);
  margin: var(--space-xs) 0 0;
  padding: 0;
  list-style: none;
}

.assistant-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-xs);
  margin-bottom: var(--space-xs);
}

.assistant-bar p {
  flex: 1 1 320px;
  font-size: var(--text-caption);
}

.error {
  margin-bottom: var(--space-xs);
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}

.written {
  display: grid;
  gap: var(--space-xxs);
  margin-bottom: var(--space-sm);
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
