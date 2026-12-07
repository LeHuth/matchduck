import { invoke } from "@tauri-apps/api/core";
import type {
  CustomerSource,
  CustomerSummary,
  ImportPlan,
  ImportResult,
  MatchSpec,
  MatrixOverview,
  QueryResult,
  Relation,
  RelationsOverview,
  Status,
  TableInfo,
} from "./types";

export const isTauri = "__TAURI_INTERNALS__" in window;

/** Every command runs in Rust (matchduck-core `Session::handle`), via Tauri IPC or the dev server. */
async function call<T>(command: string, args: object = {}): Promise<T> {
  if (isTauri) {
    return invoke<T>("call", { command, args });
  }
  const response = await fetch(`/api/${command}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(args),
  });
  const body = await response.json();
  if (!response.ok) {
    throw new Error(body.error ?? `${command} failed with ${response.status}`);
  }
  return body as T;
}

export const api = {
  status: () => call<Status>("status"),
  query: (sql: string) => call<QueryResult>("query", { sql }),
  listTables: () => call<TableInfo[]>("listTables"),
  matchSql: (spec: MatchSpec) => call<{ sql: string }>("matchSql", { spec }),
  saveAsTable: (name: string, sql: string) => call<{ table: string }>("saveAsTable", { name, sql }),
  matrixOverview: () => call<MatrixOverview>("matrixOverview"),
  addToMatrix: (source: CustomerSource) => call<CustomerSummary>("addToMatrix", { source }),
  removeFromMatrix: (customer: string) => call<MatrixOverview>("removeFromMatrix", { customer }),
  planImport: (paths: string[], prefix: string | null) => call<ImportPlan>("planImport", { paths, prefix }),
  importFiles: (paths: string[], prefix: string) => call<ImportResult>("importFiles", { paths, prefix }),
  deleteTable: (table: string) => call<null>("deleteTable", { table }),
  listRelations: () => call<RelationsOverview>("listRelations"),
  addRelation: (relation: Relation) => call<RelationsOverview>("addRelation", { relation }),
  removeRelation: (relation: Relation) => call<RelationsOverview>("removeRelation", { relation }),
  dismissSuggestion: (relation: Relation) => call<RelationsOverview>("dismissSuggestion", { relation }),
  applyKeys: () => call<RelationsOverview>("applyKeys"),
  setShareDatabase: (share: boolean) => call<Status>("setShareDatabase", { share }),
};
