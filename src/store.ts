import { computed, reactive } from "vue";
import { api } from "./api";
import type {
  AssessmentVerdict,
  CustomerSource,
  ExportResult,
  ExportTarget,
  FillCustomer,
  FillDecision,
  FillDetails,
  FillRow,
  FillStatus,
  ImportOutcome,
  ImportPlan,
  MatchSpec,
  MatrixOverview,
  QueryResult,
  IssueVerdict,
  ReferenceIssueDetails,
  ReferenceOverview,
  ReferenceSource,
  Relation,
  RelationsOverview,
  Status,
  TableInfo,
  TheaterSource,
} from "./types";

export type Page = "query" | "reference" | "fill" | "matrix" | "start" | "table" | "relations";

export const state = reactive({
  page: "query" as Page,
  status: null as Status | null,
  tables: [] as TableInfo[],
  selectedTable: null as string | null,
  relations: { relations: [], suggestions: [] } as RelationsOverview,
  /** The files waiting in the import dialog, with the table names they would get. */
  pendingImport: null as { paths: string[]; prefix: string; plan: ImportPlan } | null,
  /** The outcome of the last import, shown until dismissed. */
  lastImport: null as ImportOutcome[] | null,
  importing: false,
  /** A relation change runs; it may rebuild tables. */
  changingRelations: false,
  notice: null as string | null,
  /** The Query page: the SQL in the editor and what running it gave. */
  query: {
    sql: "",
    result: null as QueryResult | null,
    error: null as string | null,
    running: false,
    saving: false,
    /** The last match the builder wrote; "Add to matrix" pairs its tables again. */
    lastMatch: null as MatchSpec | null,
  },
  matrix: { customers: [], unresolved: [] } as MatrixOverview,
  addingToMatrix: false,
  reference: { sources: [], numbers: { total: 0, confirmed: 0, single: 0, disputed: 0 }, issues: [] } as ReferenceOverview,
  /** A reference command runs; it rebuilds the reference tables. */
  changingReference: false,
  /** The difference whose details dialog is open, and what loading them gave. */
  referenceDetails: null as { key: string; data: ReferenceIssueDetails | null; error: string | null } | null,
  /** Tables imported in this session since the reference source that reads them was last loaded. */
  reimportedTables: [] as string[],
  /** The Fill page: the customers with their last run, and the rows of the selected one. */
  fill: {
    customers: [] as FillCustomer[],
    selected: null as string | null,
    tab: "review" as FillStatus,
    /** The rows of each tab opened for the selected customer; decisions update them in place. */
    rows: {} as Partial<Record<FillStatus, FillRow[]>>,
    running: false,
    /** The data is loaded again, for example after the assistant changed decisions over MCP. */
    reloading: false,
    /** The table in the customer's database that the script updates. */
    target: { table: "dbo.Theater", idColumn: "TheaterID", ffaColumn: "FFANr" } as ExportTarget,
    preview: null as string | null,
    exported: null as ExportResult | null,
    /** The theater whose details dialog is open, and what loading them gave. */
    details: null as { theaterId: string; data: FillDetails | null; error: string | null } | null,
  },
});

export const selectedTable = computed(() =>
  state.page === "table" ? (state.tables.find((table) => table.name === state.selectedTable) ?? null) : null,
);

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

export function showTable(name: string) {
  state.selectedTable = name;
  state.page = "table";
}

export async function refreshStatus() {
  state.status = await api.status();
}

export async function setShareDatabase(share: boolean) {
  try {
    state.status = await api.setShareDatabase(share);
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

export async function setHideFfaNumbers(hide: boolean) {
  try {
    state.status = await api.setHideFfaNumbers(hide);
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

export async function refreshTables() {
  state.tables = await api.listTables();
}

export async function refreshRelations() {
  state.relations = await api.listRelations();
}

/** Opens the import dialog with a suggested source prefix. */
export async function startImport(paths: string[]) {
  if (!paths.length || state.importing) return;
  try {
    const plan = await api.planImport(paths, null);
    state.pendingImport = { paths, prefix: plan.prefix, plan };
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

let planRequest = 0;

/** Recomputes the table names for a typed prefix; only the latest answer counts. */
export async function changeImportPrefix(prefix: string) {
  const pending = state.pendingImport;
  if (!pending) return;
  pending.prefix = prefix;
  const request = ++planRequest;
  try {
    const plan = await api.planImport(pending.paths, prefix);
    if (request === planRequest && state.pendingImport === pending) pending.plan = plan;
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

export function cancelImport() {
  state.pendingImport = null;
}

/** Imports the pending files, refreshes tables and relations, and shows the last imported table. */
export async function confirmImport() {
  const pending = state.pendingImport;
  if (!pending || state.importing) return;
  state.pendingImport = null;
  state.importing = true;
  try {
    // The typed prefix, even if the preview for it hasn't arrived yet.
    const result = await api.importFiles(pending.paths, pending.prefix);
    state.lastImport = result.outcomes;
    markReimported(result.outcomes);
    if (result.keysError) state.notice = `Imported, but the foreign keys couldn't be put back: ${result.keysError}`;
    await Promise.all([refreshTables(), refreshRelations()]);
    const imported = result.outcomes.filter((outcome) => outcome.status === "imported");
    const last = imported[imported.length - 1];
    if (last) showTable(last.table);
  } catch (error) {
    state.notice = errorMessage(error);
  } finally {
    state.importing = false;
  }
}

/** Drops the table; its relations stay and show the table as missing. */
export async function deleteTable(name: string) {
  try {
    await api.deleteTable(name);
    state.page = "start";
    await Promise.all([refreshTables(), refreshRelations()]);
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

/** Runs a relation change; keys are rewritten in Rust, which can rebuild tables. */
async function changeRelations(change: () => Promise<RelationsOverview>) {
  if (state.changingRelations) return;
  state.changingRelations = true;
  try {
    state.relations = await change();
    await refreshTables();
  } catch (error) {
    state.notice = errorMessage(error);
    // The relations file changes even when the keys can't; show what it holds now. A second
    // failure here has the same cause as the notice above, so it isn't reported twice.
    await refreshRelations().catch(() => undefined);
  } finally {
    state.changingRelations = false;
  }
}

export const addRelation = (relation: Relation) => changeRelations(() => api.addRelation(relation));
export const removeRelation = (relation: Relation) => changeRelations(() => api.removeRelation(relation));
export const dismissSuggestion = (relation: Relation) => changeRelations(() => api.dismissSuggestion(relation));
export const applyKeys = () => changeRelations(() => api.applyKeys());

/** Runs the SQL in the editor; the result or DuckDB's error replaces the previous one. */
export async function runQuery() {
  const query = state.query;
  if (!query.sql.trim() || query.running) return;
  query.running = true;
  try {
    query.result = await api.query(query.sql);
    query.error = null;
  } catch (error) {
    query.result = null;
    query.error = errorMessage(error);
  } finally {
    query.running = false;
  }
}

/** Puts the SQL for a match into the editor and runs it. */
export async function writeMatchSql(spec: MatchSpec) {
  try {
    state.query.sql = (await api.matchSql(spec)).sql;
    state.query.lastMatch = spec;
  } catch (error) {
    state.query.error = errorMessage(error);
    return;
  }
  await runQuery();
}

/** Stores the editor's result as a table; returns its name, or null when it failed. */
export async function saveQueryAsTable(name: string): Promise<string | null> {
  const query = state.query;
  if (query.saving) return null;
  query.saving = true;
  try {
    const { table } = await api.saveAsTable(name, query.sql);
    await Promise.all([refreshTables(), refreshRelations()]);
    return table;
  } catch (error) {
    query.error = errorMessage(error);
    return null;
  } finally {
    query.saving = false;
  }
}

export async function refreshMatrix() {
  state.matrix = await api.matrixOverview();
}

/** Pairs the customer's theaters with SHARC cinemas; reports the counts as a notice. */
export async function addToMatrix(source: CustomerSource) {
  if (state.addingToMatrix) return;
  state.addingToMatrix = true;
  try {
    const summary = await api.addToMatrix(source);
    state.notice =
      `${summary.customer}: ${summary.pairs.toLocaleString()} pairs in the matrix` +
      (summary.unresolved ? `, ${summary.unresolved.toLocaleString()} ambiguous ones left out (see Matrix).` : ".");
    await Promise.all([refreshMatrix(), refreshTables()]);
  } catch (error) {
    state.notice = errorMessage(error);
  } finally {
    state.addingToMatrix = false;
  }
}

export async function removeFromMatrix(customer: string) {
  try {
    state.matrix = await api.removeFromMatrix(customer);
    await refreshTables();
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

export async function refreshReference() {
  state.reference = await api.referenceOverview();
}

/** The tables a source definition reads. */
export function theaterSourceTables(source: TheaterSource): string[] {
  return source.kind === "flat" ? [source.table] : [source.theater, source.address, source.city];
}

function markReimported(outcomes: ImportOutcome[]) {
  for (const outcome of outcomes) {
    if (outcome.status === "imported" && !state.reimportedTables.includes(outcome.table.toLowerCase())) {
      state.reimportedTables.push(outcome.table.toLowerCase());
    }
  }
}

/** Forgets the imports that the sources now loaded have read. */
function markLoaded(sources: ReferenceSource[]) {
  const read = new Set(sources.flatMap((source) => source.tables.flatMap(theaterSourceTables)).map((table) => table.toLowerCase()));
  state.reimportedTables = state.reimportedTables.filter((table) => !read.has(table));
}

/** Runs a reference change; returns DuckDB's or the backend's message when it failed. */
async function changeReference(change: () => Promise<ReferenceOverview>): Promise<string | null> {
  if (state.changingReference) return "Another change to the reference is still running.";
  state.changingReference = true;
  try {
    state.reference = await change();
    await refreshTables();
    return null;
  } catch (error) {
    return errorMessage(error);
  } finally {
    state.changingReference = false;
  }
}

/** A person's assessment of a difference, which settles it; null removes the stored one. */
export const assessReferenceIssue = (key: string, verdict: IssueVerdict | null) =>
  changeReference(() => api.assessReferenceIssue(key, verdict));

/** Confirms the assistant's assessments of these differences, or with null of all, which settles them. */
export const confirmReferenceAssessments = (keys: string[] | null) =>
  changeReference(() => api.confirmReferenceAssessments(keys));

/** Opens the details dialog of a difference and loads them; a late answer for another one is dropped. */
export async function openReferenceDetails(key: string) {
  state.referenceDetails = { key, data: null, error: null };
  try {
    const data = await api.referenceIssueDetails(key);
    if (state.referenceDetails?.key === key) state.referenceDetails.data = data;
  } catch (error) {
    if (state.referenceDetails?.key === key) state.referenceDetails.error = errorMessage(error);
  }
}

export function closeReferenceDetails() {
  state.referenceDetails = null;
}

/** Adds or replaces a source and loads its rows; the dialog shows the error itself. */
export async function setReferenceSource(source: ReferenceSource): Promise<string | null> {
  const error = await changeReference(() => api.setReferenceSource(source));
  if (!error) markLoaded([source]);
  return error;
}

/** Loads a source again from its tables, after a newer export was imported. */
export async function reloadReferenceSource(source: ReferenceSource) {
  const error = await changeReference(() => api.setReferenceSource({ name: source.name, tables: source.tables }));
  if (error) state.notice = error;
  else markLoaded([source]);
}

export async function removeReferenceSource(name: string) {
  const error = await changeReference(() => api.removeReferenceSource(name));
  if (error) state.notice = error;
}

/** Reloads every source whose tables exist. */
export async function rebuildReference() {
  const error = await changeReference(() => api.rebuildReference());
  if (error) state.notice = error;
  else markLoaded(state.reference.sources.filter((source) => !source.missingTables.length));
}

export const selectedFillCustomer = computed(
  () => state.fill.customers.find((customer) => customer.customer === state.fill.selected) ?? null,
);

export async function refreshFill() {
  const fill = state.fill;
  fill.customers = await api.fillOverview();
  if (!fill.customers.some((customer) => customer.customer === fill.selected)) {
    selectFillCustomer(fill.customers[0]?.customer ?? null);
  } else {
    await loadFillRows(true);
  }
}

/** Loads the customers and the open rows again, to show what the assistant changed meanwhile. */
export async function reloadFill() {
  const fill = state.fill;
  if (fill.running || fill.reloading) return;
  fill.reloading = true;
  const before = JSON.stringify(selectedFillCustomer.value?.counts ?? null);
  try {
    await refreshFill();
    if (JSON.stringify(selectedFillCustomer.value?.counts ?? null) !== before) fill.preview = null;
  } catch (error) {
    state.notice = errorMessage(error);
  } finally {
    fill.reloading = false;
  }
}

/** Shows another customer; its open tab and the review, which the export counts, load at once. */
export function selectFillCustomer(name: string | null) {
  const fill = state.fill;
  fill.selected = name;
  fill.rows = {};
  fill.preview = null;
  fill.exported = null;
  fill.details = null;
  if (name) void loadFillRows();
}

export function openFillTab(status: FillStatus) {
  state.fill.tab = status;
  void loadFillRows();
}

/** Loads the open tab again, and the review when it isn't loaded yet or `withReview` is set; a late answer for another customer is dropped. */
export async function loadFillRows(withReview = false) {
  const fill = state.fill;
  const customer = fill.selected;
  if (!customer) return;
  const statuses: FillStatus[] =
    fill.tab === "review" || (fill.rows.review && !withReview) ? [fill.tab] : [fill.tab, "review"];
  try {
    const loaded = await Promise.all(statuses.map((status) => api.fillRows(customer, status)));
    if (fill.selected !== customer) return;
    statuses.forEach((status, index) => (fill.rows[status] = loaded[index]));
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

function putFillCustomer(customer: FillCustomer) {
  const fill = state.fill;
  const index = fill.customers.findIndex((known) => known.customer.toLowerCase() === customer.customer.toLowerCase());
  if (index < 0) fill.customers.push(customer);
  else fill.customers[index] = customer;
}

/** Saves the customer with its theater source and runs the fill; returns the error, or null. */
export async function runFill(customer: string, source: TheaterSource): Promise<string | null> {
  const fill = state.fill;
  if (fill.running) return "The fill is still running.";
  fill.running = true;
  try {
    const result = await api.runFill(customer, source);
    putFillCustomer(result);
    selectFillCustomer(result.customer);
    await refreshTables();
    return null;
  } catch (error) {
    return errorMessage(error);
  } finally {
    fill.running = false;
  }
}

/** Puts a changed row and its customer in place in every loaded tab. */
function putFillRow(result: { row: FillRow; customer: FillCustomer }) {
  const fill = state.fill;
  putFillCustomer(result.customer);
  for (const rows of Object.values(fill.rows)) {
    if (!rows) continue;
    const index = rows.findIndex((row) => row.theaterId === result.row.theaterId);
    if (index >= 0) rows[index] = result.row;
  }
  fill.preview = null;
}

/** Stores a person's decision for a theater of the selected customer; returns the error, or null. */
export async function decideFill(theaterId: string, decision: FillDecision | { kind: "clear" }): Promise<string | null> {
  const customer = state.fill.selected;
  if (!customer) return null;
  try {
    putFillRow(await api.decideFill(customer, theaterId, decision));
    return null;
  } catch (error) {
    return errorMessage(error);
  }
}

/** Stores a person's assessment of a difference, or clears it with null; returns the error, or null. */
export async function assessFill(theaterId: string, verdict: AssessmentVerdict | null): Promise<string | null> {
  const customer = state.fill.selected;
  if (!customer) return null;
  try {
    putFillRow(await api.assessFillDifference(customer, theaterId, verdict ? { verdict } : null));
    return null;
  } catch (error) {
    return errorMessage(error);
  }
}

/** Confirms the assistant's decisions and assessments for these theaters, or all; returns the error, or null. */
export async function confirmFill(theaterIds?: string[]): Promise<string | null> {
  const fill = state.fill;
  const customer = fill.selected;
  if (!customer) return null;
  try {
    putFillCustomer(await api.confirmFillDecisions(customer, theaterIds));
    fill.preview = null;
    if (!theaterIds) {
      await loadFillRows(true);
      return null;
    }
    for (const rows of Object.values(fill.rows)) {
      for (const row of rows ?? []) {
        if (!theaterIds.includes(row.theaterId)) continue;
        if (row.decision?.by === "assistant") row.decision.confirmed = true;
        if (row.assessment?.by === "assistant") row.assessment.confirmed = true;
      }
    }
    return null;
  } catch (error) {
    return errorMessage(error);
  }
}

/** Opens the details dialog of a theater of the selected customer and loads them; a late answer for another theater is dropped. */
export async function openFillDetails(theaterId: string) {
  const fill = state.fill;
  const customer = fill.selected;
  if (!customer) return;
  const details = { theaterId, data: null as FillDetails | null, error: null as string | null };
  fill.details = details;
  try {
    const data = await api.fillDetails(customer, theaterId);
    if (fill.details?.theaterId === theaterId && fill.selected === customer) fill.details.data = data;
  } catch (error) {
    if (fill.details?.theaterId === theaterId) fill.details.error = errorMessage(error);
  }
}

export function closeFillDetails() {
  state.fill.details = null;
}

export async function removeFillCustomer(name: string) {
  try {
    state.fill.customers = await api.removeFillCustomer(name);
    if (state.fill.selected === name) selectFillCustomer(state.fill.customers[0]?.customer ?? null);
    await refreshTables();
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

/** Puts the script the export would write into `state.fill.preview`; returns the error, or null. */
export async function previewFillScript(): Promise<string | null> {
  const customer = state.fill.selected;
  if (!customer) return null;
  try {
    const { script } = await api.previewFillScript(customer, { ...state.fill.target });
    if (state.fill.selected === customer) state.fill.preview = script;
    return null;
  } catch (error) {
    return errorMessage(error);
  }
}

/** Writes the fill script, the undo script, and the report into `directory`; returns the error, or null. */
export async function exportFill(directory: string): Promise<string | null> {
  const customer = state.fill.selected;
  if (!customer) return null;
  try {
    const result = await api.exportFill(customer, directory, { ...state.fill.target });
    if (state.fill.selected === customer) state.fill.exported = result;
    return null;
  } catch (error) {
    return errorMessage(error);
  }
}
