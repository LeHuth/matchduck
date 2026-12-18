import { queueDecision, selectTeamCustomer } from "./team";
import { computed, reactive, watch } from "vue";
import { api, onCommandError } from "./api";
import { teamFileKind } from "./pickFiles";
import type {
  AssessmentVerdict,
  Backup,
  CustomerSource,
  CustomerSummary,
  ExportResult,
  ExportTarget,
  FillCustomer,
  FillDecision,
  FillDetails,
  FillRow,
  FillSource,
  FillStatus,
  ImportOutcome,
  ImportPlan,
  LoadReport,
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
  TransferPreview,
  TransferResult,
} from "./types";

export type Page = "query" | "reference" | "fill" | "matrix" | "start" | "table" | "relations";

/** A team file in its dialog: a reference file or customer package (transfer), or a decisions file. */
export type TeamFile = { path: string; busy: boolean; error: string | null } & (
  | { kind: "transfer"; preview: TransferPreview }
  | { kind: "decisions"; preview: LoadReport }
);

/** What opening a team file did. */
export type TeamReport = { kind: "transfer"; result: TransferResult } | { kind: "decisions"; report: LoadReport };

/** What a button that writes a team file did: the file it wrote, or the error. */
export interface Written {
  file: string | null;
  error: string | null;
  /** One sentence on what the file holds. */
  detail?: string;
}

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
  matrix: { customers: [], unresolved: [], severalTheaters: [] } as MatrixOverview,
  addingToMatrix: false,
  reference: { sources: [], numbers: { total: 0, confirmed: 0, single: 0, disputed: 0 }, issues: [] } as ReferenceOverview,
  /** A reference command runs; it rebuilds the reference tables. */
  changingReference: false,
  /** The difference whose details dialog is open, and what loading them gave. */
  referenceDetails: null as { key: string; data: ReferenceIssueDetails | null; error: string | null } | null,
  /** Tables imported in this session since the reference source that reads them was last loaded. */
  reimportedTables: [] as string[],
  /** The assistant's change count as last seen; components that show its work reload when it moves. */
  assistantChanges: 0,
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
    /** The review is shown one theater at a time in the whole window, without the rest of the app. */
    /** only: the theaters the screen was opened for, when not the whole open review. */
    focus: null as { ids: string[]; only: FocusOnly | null; pass: number } | null,
  },
  /** The team file waiting in its dialog; nothing changes until it is confirmed. */
  teamFile: null as TeamFile | null,
  /** What opening the last team file did, shown on its page until dismissed. */
  teamReport: null as TeamReport | null,
  /** A team file is read, written, or opened, or a backup restored. */
  teamWorking: false,
  /** fill.json or reference.json isn't valid JSON; the message names the newest backup. */
  brokenFile: null as { kind: Backup["kind"]; message: string } | null,
});

watch(() => state.page === "fill" ? state.fill.selected : null, selectTeamCustomer);

const BROKEN_FILE = /(?:^|[\\/])(fill|reference)\.json is not valid JSON: /;

onCommandError((message) => {
  const broken = BROKEN_FILE.exec(message);
  if (broken) state.brokenFile = { kind: broken[1] as Backup["kind"], message };
});

export const selectedTable = computed(() =>
  state.page === "table" ? (state.tables.find((table) => table.name === state.selectedTable) ?? null) : null,
);

const ASSISTANT_POLL_MS = 2000;
let assistantChangesSeen: number | null = null;

/** Reloads the page shown when the assistant changed something over MCP since the last look. */
async function pollAssistantChanges() {
  if (document.hidden) return;
  let changes: number;
  try {
    changes = await api.assistantChanges();
  } catch {
    return; // The next poll tries again; a lasting problem shows in the page's own commands.
  }
  const changed = assistantChangesSeen !== null && changes !== assistantChangesSeen;
  assistantChangesSeen = changes;
  if (!changed) return;
  state.assistantChanges = changes;
  try {
    // The Fill page shows the reference's disputes too, in Focus mode.
    if (state.page === "fill") await reloadFill();
    if ((state.page === "fill" || state.page === "reference") && !state.changingReference) await refreshReference();
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

/** Shows the assistant's decisions, assessments, and notes as they come, without a Reload. */
export function watchAssistantChanges() {
  setInterval(() => void pollAssistantChanges(), ASSISTANT_POLL_MS);
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** `2026-12-11T14:11:00Z` as `2026-12-11 14:11:00 UTC`. */
export function utcTime(at: string): string {
  return `${at.slice(0, 10)} ${at.slice(11, 19)} UTC`;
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

const matrixNotice = (summary: CustomerSummary) =>
  `${summary.customer}: ${summary.pairs.toLocaleString()} pairs in the matrix` +
  (summary.severalTheaters ? `, ${summary.severalTheaters.toLocaleString()} SHARC cinemas with several theaters` : "") +
  (summary.unresolved ? `, ${summary.unresolved.toLocaleString()} ambiguous ones left out (see Matrix).` : ".");

/** Pairs the customer's theaters with SHARC cinemas; reports the counts as a notice. */
export async function addToMatrix(source: CustomerSource) {
  if (state.addingToMatrix) return;
  state.addingToMatrix = true;
  try {
    state.notice = matrixNotice(await api.addToMatrix(source));
    await Promise.all([refreshMatrix(), refreshTables()]);
  } catch (error) {
    state.notice = errorMessage(error);
  } finally {
    state.addingToMatrix = false;
  }
}

/** Like `addToMatrix`, by the numbers of the customer's fill; returns the error, if any. */
export async function addFillToMatrix(source: FillSource): Promise<string | null> {
  if (state.addingToMatrix) return "The matrix is still being updated.";
  state.addingToMatrix = true;
  try {
    state.notice = matrixNotice(await api.addFillToMatrix(source));
    await Promise.all([refreshMatrix(), refreshTables()]);
    return null;
  } catch (error) {
    return errorMessage(error);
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
  if (fill.selected !== result.customer.customer) return;
  for (const rows of Object.values(fill.rows)) {
    if (!rows) continue;
    const index = rows.findIndex((row) => row.theaterId === result.row.theaterId);
    if (index >= 0) rows[index] = result.row;
  }
  fill.preview = null;
}

/** A review theater a person still has to look at: undecided, or decided only by the assistant. */
export const awaitsPerson = (row: FillRow) => !row.decision || (row.decision.by === "assistant" && !row.decision.confirmed);

/** In Focus mode, null restores the decision that preceded this person's choice. */
export async function focusDecision(theaterId: string, decision: FillDecision | null): Promise<string | null> {
  const customer = state.fill.selected;
  if (!customer) return "Choose a customer first.";
  try {
    const result = await api.focusDecision(customer, theaterId, decision);
    putFillRow(result);
    queueDecision(customer, theaterId, result.row.decision);
    return null;
  } catch (error) {
    return errorMessage(error);
  }
}

/** Stores a person's decision for a theater of the selected customer; returns the error, or null. */
export async function decideFill(theaterId: string, decision: FillDecision | { kind: "clear" }): Promise<string | null> {
  const customer = state.fill.selected;
  if (!customer) return null;
  try {
    const result = await api.decideFill(customer, theaterId, decision);
    putFillRow(result);
    queueDecision(customer, theaterId, result.row.decision);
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
    // Focus and Review confirm an existing AI choice without calling decideFill.
    // Capture the selected rows before the await, since the user can switch customers.
    const confirmations = theaterIds
      ? (fill.rows.review ?? []).flatMap(({ theaterId, decision }) =>
          theaterIds.includes(theaterId) && decision?.by === "assistant" &&
          !decision.confirmed && decision.kind !== "suggest" ? [{ theaterId, decision }] : [])
      : [];
    putFillCustomer(await api.confirmFillDecisions(customer, theaterIds));
    for (const { theaterId, decision } of confirmations) queueDecision(customer, theaterId, decision);
    if (fill.selected !== customer) return null;
    fill.preview = null;
    if (!theaterIds) {
      await loadFillRows(true);
      return null;
    }
    for (const rows of Object.values(fill.rows)) {
      for (const row of rows ?? []) {
        if (!theaterIds.includes(row.theaterId)) continue;
        if (row.decision?.by === "assistant" && row.decision.kind !== "suggest") row.decision.confirmed = true;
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
  const dialog = fill.details;
  try {
    const data = await api.fillDetails(customer, theaterId);
    if (fill.details === dialog) dialog.data = data;
  } catch (error) {
    if (fill.details === dialog) dialog.error = errorMessage(error);
  }
}

export function closeFillDetails() {
  state.fill.details = null;
}

// Skipping is personal navigation state. Keep it out of shared decisions and packages.
const skipKey = computed(() => {
  const customer = selectedFillCustomer.value;
  return JSON.stringify(["matchduck.skips", customer?.customer, customer?.runStamp ?? customer?.ranAt]);
});
const skipped = computed(() => {
  const key = skipKey.value;
  const ids = reactive(new Set<string>());
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? "[]");
    if (Array.isArray(saved)) for (const id of saved) if (typeof id === "string") ids.add(id);
  } catch {
    // Storage may be unavailable in the webview.
  }
  return ids;
});

export function skipTheater(id: string) {
  skipped.value.add(id);
  try {
    localStorage.setItem(skipKey.value, JSON.stringify([...skipped.value]));
  } catch {
    // Keep skips available in memory for this run.
  }
}

export const openReview = computed(() => (state.fill.rows.review ?? []).filter(awaitsPerson));
export const skippedReview = computed(() => openReview.value.filter(row => skipped.value.has(row.theaterId)));
/** The review theaters the assistant decided or suggested a number for, and no person confirmed yet. */
export const assistantReview = computed(() => openReview.value.filter(row => row.decision?.by === "assistant"));

/** Which part of the open review Focus mode steps through, when not all of it. */
export type FocusOnly = "skipped" | "assistant";

export function openFillFocus(only: FocusOnly | null = null) {
  const queue = only === "skipped" ? skippedReview : only === "assistant" ? assistantReview : openReview;
  const ids = queue.value.map(row => row.theaterId);
  if (!ids.length) return;
  state.fill.details = null;
  state.fill.focus = { ids, only, pass: (state.fill.focus?.pass ?? 0) + 1 };
}

export function closeFillFocus() {
  state.fill.details = null;
  state.fill.focus = null;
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

/** Opens a dropped team file, or the import dialog for everything else. */
export async function openDroppedFiles(paths: string[]) {
  if (!paths.some((path) => teamFileKind(path))) return startImport(paths);
  if (paths.length > 1) {
    state.notice =
      "matchduck opens one reference file, customer package, or decisions file at a time. Drop it on its own, and " +
      "the files to import separately.";
    return;
  }
  await openTeamFile(paths[0]);
}

/** Shows what opening a team file would do; nothing changes until `confirmTeamFile`. */
export async function openTeamFile(path: string) {
  const kind = teamFileKind(path);
  if (!kind) {
    state.notice =
      "matchduck opens reference files and customer packages (.matchduck) and decisions files (.json). To import a " +
      "table, click Import files instead.";
    return;
  }
  if (state.teamWorking) return;
  state.teamWorking = true;
  state.notice = null;
  try {
    state.teamFile =
      kind === "transfer"
        ? { kind, path, busy: false, error: null, preview: await api.inspectTransferFile(path) }
        : { kind, path, busy: false, error: null, preview: await api.loadDecisions(path, "preview") };
  } catch (error) {
    state.notice = errorMessage(error);
  } finally {
    state.teamWorking = false;
  }
}

export function cancelTeamFile() {
  if (!state.teamFile?.busy) state.teamFile = null;
}

/** Opens the team file of the dialog, then shows its page with the report: the reference, or the customer on Fill. */
export async function confirmTeamFile(mode: "fileWins" | "keepMine" = "fileWins") {
  const pending = state.teamFile;
  if (!pending || pending.busy) return;
  pending.busy = true;
  pending.error = null;
  state.teamWorking = true;
  let report: TeamReport;
  try {
    report =
      pending.kind === "transfer"
        ? { kind: "transfer", result: await api.openTransferFile(pending.path) }
        : { kind: "decisions", report: await api.loadDecisions(pending.path, mode) };
  } catch (error) {
    pending.busy = false;
    pending.error = errorMessage(error);
    state.teamWorking = false;
    return;
  }
  state.teamFile = null;
  state.teamReport = report;
  try {
    if (report.kind === "decisions") {
      await showFillCustomer(report.report.customerSummary.customer);
    } else if (report.result.customer) {
      await refreshTables();
      await showFillCustomer(report.result.customer.customer);
    } else {
      await refreshTables();
      if (report.result.reference) state.reference = report.result.reference;
      else await refreshReference();
      markLoaded(state.reference.sources);
      state.page = "reference";
    }
    await refreshStatus();
  } catch (error) {
    state.notice = errorMessage(error);
  } finally {
    state.teamWorking = false;
  }
}

/** The page that shows a team file's report. */
export function teamReportPage(report: TeamReport): Page {
  return report.kind === "transfer" && !report.result.customer ? "reference" : "fill";
}

async function showFillCustomer(name: string) {
  const fill = state.fill;
  fill.customers = await api.fillOverview();
  const known = fill.customers.find((customer) => customer.customer.toLowerCase() === name.toLowerCase());
  selectFillCustomer(known?.customer ?? fill.customers[0]?.customer ?? null);
  fill.focus = null;
  state.page = "fill";
}

async function writeTeamFile(write: () => Promise<Written>): Promise<Written> {
  if (state.teamWorking) return { file: null, error: "matchduck is still writing or opening another file." };
  state.teamWorking = true;
  try {
    return await write();
  } catch (error) {
    return { file: null, error: errorMessage(error) };
  } finally {
    state.teamWorking = false;
  }
}

/** Writes the reference file, with the sources' tables and the settled differences, into `directory`. */
export const saveReferenceFile = (directory: string) =>
  writeTeamFile(async () => {
    const { file, manifest } = await api.exportReference(directory);
    const tables = manifest.tables.length;
    return { file, error: null, detail: `It holds ${tables} ${tables === 1 ? "table" : "tables"} and the settled differences.` };
  });

/** Writes the selected customer's package: its tables, its fill definition, and its decisions so far. */
export const createPackage = (directory: string) =>
  writeTeamFile(async () => {
    const customer = state.fill.selected ?? "";
    const { file, manifest } = await api.createPackage(customer, directory);
    const decisions = Object.keys(manifest.customer.decisions ?? {}).length;
    const assessments = Object.keys(manifest.customer.assessments ?? {}).length;
    const plural = (count: number, one: string, several: string) => `${count.toLocaleString()} ${count === 1 ? one : several}`;
    return {
      file,
      error: null,
      detail: `It holds ${plural(decisions, "decision", "decisions")} and ${plural(assessments, "assessment", "assessments")}.`,
    };
  });

/** Writes the selected customer's decisions file, as every export does. */
export const saveDecisions = (directory: string) =>
  writeTeamFile(async () => {
    const saved = await api.saveDecisions(state.fill.selected ?? "", directory);
    const plural = (count: number, one: string, several: string) => `${count.toLocaleString()} ${count === 1 ? one : several}`;
    return {
      file: saved.file,
      error: null,
      detail: `It holds ${plural(saved.decisions, "decision", "decisions")} and ${plural(saved.assessments, "assessment", "assessments")}.`,
    };
  });

/** Copies every backup to `folder` as well, or with null stops it. */
export async function setBackupFolder(folder: string | null) {
  try {
    state.status = await api.setBackupFolder(folder);
  } catch (error) {
    state.notice = errorMessage(error);
  }
}

export const listBackups = () => api.listBackups();

/** Puts a backup in place of its file and loads what it holds; returns the error, or null. */
export async function restoreBackup(backup: Backup): Promise<string | null> {
  if (state.teamWorking) return "matchduck is still writing or opening another file.";
  state.teamWorking = true;
  try {
    await api.restoreBackup(backup.name);
  } catch (error) {
    return errorMessage(error);
  } finally {
    state.teamWorking = false;
  }
  if (state.brokenFile?.kind === backup.kind) state.brokenFile = null;
  state.notice =
    (backup.kind === "fill" ? `The decisions of ${utcTime(backup.savedAt)} are back.` : `The reference of ${utcTime(backup.savedAt)} is back.`) +
    " matchduck kept the file it replaced, in case you need it.";
  try {
    await refreshStatus();
    if (backup.kind === "fill") await refreshFill();
    else await refreshReference();
  } catch (error) {
    state.notice = errorMessage(error);
  }
  return null;
}
