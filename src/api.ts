import { invoke } from "@tauri-apps/api/core";
import type {
  AssessmentVerdict,
  CustomerSource,
  CustomerSummary,
  ExportResult,
  ExportTarget,
  FillCustomer,
  FillDecision,
  FillDetails,
  FillRow,
  FillStatus,
  ImportPlan,
  ImportResult,
  MatchSpec,
  MatrixOverview,
  QueryResult,
  IssueVerdict,
  KnowledgeEntry,
  ReferenceIssueDetails,
  ReferenceOverview,
  ReferenceSource,
  Relation,
  RelationsOverview,
  Status,
  TableInfo,
  TheaterSource,
} from "./types";

export const isTauri = "__TAURI_INTERNALS__" in window;

/** The most rows a list command returns (`api::ROW_LIMIT` in matchduck-core). */
export const ROW_LIMIT = 1000;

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
  suggestTheaterSource: (table: string) => call<TheaterSource>("suggestTheaterSource", { table }),
  referenceOverview: () => call<ReferenceOverview>("referenceOverview"),
  setReferenceSource: (source: ReferenceSource) => call<ReferenceOverview>("setReferenceSource", { source }),
  removeReferenceSource: (name: string) => call<ReferenceOverview>("removeReferenceSource", { name }),
  rebuildReference: () => call<ReferenceOverview>("rebuildReference"),
  knowledge: () => call<KnowledgeEntry[]>("knowledge"),
  addKnowledge: (topic: string, text: string) => call<KnowledgeEntry[]>("addKnowledge", { topic, text }),
  removeKnowledge: (id: number) => call<KnowledgeEntry[]>("removeKnowledge", { id }),
  referenceIssueDetails: (key: string) => call<ReferenceIssueDetails>("referenceIssueDetails", { key }),
  /** null removes the assessment. */
  assessReferenceIssue: (key: string, verdict: IssueVerdict | null) =>
    call<ReferenceOverview>("assessReferenceIssue", { key, assessment: verdict && { verdict } }),
  /** null confirms all of the assistant's assessments. */
  confirmReferenceAssessments: (keys: string[] | null) =>
    call<ReferenceOverview>("confirmReferenceAssessments", { keys }),
  fillOverview: () => call<FillCustomer[]>("fillOverview"),
  runFill: (customer: string, source: TheaterSource) => call<FillCustomer>("runFill", { customer, source }),
  fillRows: (customer: string, status: FillStatus) => call<FillRow[]>("fillRows", { customer, status }),
  fillDetails: (customer: string, theaterId: string) => call<FillDetails>("fillDetails", { customer, theaterId }),
  decideFill: (customer: string, theaterId: string, decision: FillDecision | { kind: "clear" }) =>
    call<{ row: FillRow; customer: FillCustomer }>("decideFill", { customer, theaterId, decision }),
  assessFillDifference: (customer: string, theaterId: string, assessment: { verdict: AssessmentVerdict; note?: string } | null) =>
    call<{ row: FillRow; customer: FillCustomer }>("assessFillDifference", { customer, theaterId, assessment }),
  confirmFillDecisions: (customer: string, theaterIds?: string[]) =>
    call<FillCustomer>("confirmFillDecisions", { customer, theaterIds }),
  removeFillCustomer: (customer: string) => call<FillCustomer[]>("removeFillCustomer", { customer }),
  previewFillScript: (customer: string, target: ExportTarget) =>
    call<{ script: string }>("previewFillScript", { customer, target }),
  exportFill: (customer: string, directory: string, target: ExportTarget) =>
    call<ExportResult>("exportFill", { customer, directory, target }),
  planImport: (paths: string[], prefix: string | null) => call<ImportPlan>("planImport", { paths, prefix }),
  importFiles: (paths: string[], prefix: string) => call<ImportResult>("importFiles", { paths, prefix }),
  deleteTable: (table: string) => call<null>("deleteTable", { table }),
  listRelations: () => call<RelationsOverview>("listRelations"),
  addRelation: (relation: Relation) => call<RelationsOverview>("addRelation", { relation }),
  removeRelation: (relation: Relation) => call<RelationsOverview>("removeRelation", { relation }),
  dismissSuggestion: (relation: Relation) => call<RelationsOverview>("dismissSuggestion", { relation }),
  applyKeys: () => call<RelationsOverview>("applyKeys"),
  setShareDatabase: (share: boolean) => call<Status>("setShareDatabase", { share }),
  setHideFfaNumbers: (hide: boolean) => call<Status>("setHideFfaNumbers", { hide }),
};
