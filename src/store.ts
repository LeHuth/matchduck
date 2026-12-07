import { computed, reactive } from "vue";
import { api } from "./api";
import type {
  CustomerSource,
  ImportOutcome,
  ImportPlan,
  MatchSpec,
  MatrixOverview,
  QueryResult,
  Relation,
  RelationsOverview,
  Status,
  TableInfo,
} from "./types";

export type Page = "query" | "matrix" | "start" | "table" | "relations";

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
