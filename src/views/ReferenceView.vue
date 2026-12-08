<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { ChevronDown, ChevronRight, Pencil, Plus, RefreshCw, Trash2 } from "lucide-vue-next";
import ReferenceSourceDialog from "../components/ReferenceSourceDialog.vue";
import {
  errorMessage,
  rebuildReference,
  refreshReference,
  reloadReferenceSource,
  removeReferenceSource,
  state,
  theaterSourceTables,
} from "../store";
import type { IssueSide, ReferenceIssue, ReferenceIssueKind, ReferenceSource, ReferenceSourceSummary } from "../types";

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
const expanded = reactive(new Set<ReferenceIssueKind>());

const reference = computed(() => state.reference);
const busy = computed(() => state.changingReference);

function matches(issue: ReferenceIssue, needle: string): boolean {
  const sides = issue.b ? [issue.a, issue.b] : [issue.a];
  return (
    String(issue.ffaNr ?? "").includes(needle) ||
    sides.some((side) => [side.name, side.city, side.ffa].some((value) => value.toLowerCase().includes(needle)))
  );
}

const issueGroups = computed(() => {
  const needle = filter.value.trim().toLowerCase();
  return groups
    .map((group) => {
      const all = reference.value.issues.filter((issue) => issue.kind === group.kind);
      const shown = needle ? all.filter((issue) => matches(issue, needle)) : all;
      const collapsed = shown.length > COLLAPSE_OVER && !expanded.has(group.kind);
      return { ...group, total: all.length, shown, collapsed };
    })
    .filter((group) => group.shown.length);
});

const reimported = (source: ReferenceSourceSummary) =>
  source.tables.flatMap(theaterSourceTables).filter((table) => state.reimportedTables.includes(table.toLowerCase()));

const place = (side: IssueSide) => [side.street, [side.postalCode, side.city].filter(Boolean).join(" ")].filter(Boolean).join(", ");

const issueKey = (issue: ReferenceIssue) =>
  [issue.kind, issue.a.source, issue.a.id, issue.a.ffa, issue.b?.source, issue.b?.id, issue.b?.ffa].join("|");

function toggle(kind: ReferenceIssueKind) {
  if (expanded.has(kind)) expanded.delete(kind);
  else expanded.add(kind);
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

    <section v-if="!reference.sources.length" class="card">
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
          <button class="pill active" :disabled="busy" @click="editing = 'new'"><Plus :size="13" /> Add source</button>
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
          has different numbers. Disputed numbers are never filled in automatically.
        </p>
      </section>

      <section class="card">
        <div class="card-header">
          <span class="card-title">Differences</span>
          <span class="muted">{{ reference.issues.length.toLocaleString() }}</span>
          <span class="spacer" />
          <input v-if="reference.issues.length" v-model="filter" class="filter" placeholder="Filter by name, town, or number" spellcheck="false" />
        </div>
        <p v-if="!reference.issues.length" class="muted">The sources agree.</p>
        <p v-else-if="!issueGroups.length" class="muted">Nothing matches the filter.</p>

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
            <li v-for="issue in group.shown" :key="issueKey(issue)">
              <div class="sides">
                <div v-for="side in issue.b ? [issue.a, issue.b] : [issue.a]" :key="`${side.source}|${side.id}`" class="side">
                  <div class="side-head">
                    <span class="strong">{{ side.source }}</span>
                    <span class="mono muted">ID {{ side.id }}</span>
                    <span class="spacer" />
                    <span class="mono ffa">{{ side.ffa }}</span>
                  </div>
                  <div>{{ side.name || "no name" }}</div>
                  <div class="muted">{{ place(side) || "no address" }}</div>
                </div>
              </div>
              <p class="detail muted">{{ issue.detail }}</p>
            </li>
          </ul>
        </div>
      </section>
    </template>

    <ReferenceSourceDialog
      v-if="editing"
      :source="editing === 'new' ? null : { name: editing.name, tables: editing.tables }"
      @close="editing = null"
    />
  </div>
</template>

<style scoped>
.reference {
  display: grid;
  gap: 12px;
  max-width: 1100px;
  min-width: 0;
}

h1 {
  margin: 0 0 4px;
  font-size: 18px;
  font-weight: 500;
}

h2 {
  margin: 0;
  font-size: 13px;
  font-weight: 500;
}

p {
  margin: 0;
}

.steps {
  margin: 8px 0 0;
  padding-left: 20px;
}

.steps li + li {
  margin-top: 4px;
}

.empty-actions {
  margin-top: 12px;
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
  font-size: 11.5px;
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
  font-size: 12px;
  overflow-wrap: anywhere;
}

.actions {
  display: flex;
  justify-content: flex-end;
  gap: 6px;
}

.counts {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(120px, 1fr));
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

.note {
  margin-top: 10px;
  font-size: 12px;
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

.group {
  padding-top: 10px;
  border-top: 1px solid var(--border);
}

.group + .group {
  margin-top: 10px;
}

.group-header {
  display: flex;
  align-items: center;
  gap: 8px;
}

.toggle {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  margin-left: -4px;
  padding: 0 4px 0 0;
  border: 0;
  background: none;
  color: var(--text-1);
}

.toggle svg {
  color: var(--text-2);
}

.explanation {
  font-size: 12px;
}

.issues {
  display: grid;
  margin: 6px 0 0;
  padding: 0;
  list-style: none;
}

.issues li {
  padding: 8px 0;
  border-bottom: 1px solid var(--border);
}

.issues li:last-child {
  border-bottom: 0;
}

.sides {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
  gap: 8px;
}

.side {
  min-width: 0;
  padding: 6px 10px;
  border-radius: var(--radius);
  background: var(--band);
  overflow-wrap: anywhere;
}

.side-head {
  display: flex;
  align-items: baseline;
  gap: 8px;
}

.spacer {
  flex: 1;
}

.ffa {
  font-weight: 500;
}

.detail {
  margin-top: 4px;
  font-size: 12px;
}
</style>
