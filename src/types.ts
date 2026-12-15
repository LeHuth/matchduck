import type { Component } from "vue";

export interface Status {
  duckdbVersion: string;
  dataDir: string;
  databaseFile: string;
  /** The file is opened per command, so other tools can open it in between. */
  shareDatabase: boolean;
  mcpUrl: string | null;
  mcpToken: string | null;
  /** The second folder that every backup is copied to, such as a network share. */
  backupFolder: string | null;
  /** UTC, as `2026-12-11T14:11:00Z`; null before the first backup. */
  lastBackupAt: string | null;
  /** One sentence on the last backup that failed. */
  backupProblem: string | null;
}

export interface QueryResult {
  columns: string[];
  rows: unknown[][];
  truncated: boolean;
}

export type JoinKind = "all" | "left" | "matches";

export interface MatchSpec {
  left: string;
  leftColumn: string;
  right: string;
  rightColumn: string;
  join: JoinKind;
  /** Treats 0 as no value, as exports often use it for "no number". */
  ignoreZero: boolean;
}

export interface CustomerSource {
  customer: string;
  left: string;
  leftKey: string;
  right: string;
  rightKey: string;
  ignoreZero: boolean;
  /** Which table of the match holds the SHARC cinemas. */
  sharcSide: "left" | "right";
  sharcIdColumn: string;
  customerIdColumn: string;
}

/** A customer that has a fill run, and the SHARC table its theaters pair with. */
export interface FillSource {
  customer: string;
  sharcTable: string;
  sharcKey: string;
  sharcIdColumn: string;
}

export interface CustomerSummary {
  customer: string;
  pairs: number;
  unresolved: number;
  /** SHARC cinemas paired with more than one of the customer's theaters. */
  severalTheaters: number;
  matchedBy: string;
  matchedAt: string;
}

export interface Unresolved {
  customer: string;
  sharcKinoId: string;
  customerTheaterId: string;
  reason: string;
}

/** A SHARC cinema paired with several theaters of one customer, such as an old and a new record. */
export interface SeveralTheaters {
  customer: string;
  sharcKinoId: string;
  /** As the matrix cell shows them: "38, 4657". */
  customerTheaterIds: string;
}

export interface MatrixOverview {
  customers: CustomerSummary[];
  unresolved: Unresolved[];
  severalTheaters: SeveralTheaters[];
}

export interface ColumnInfo {
  name: string;
  dataType: string;
}

export interface TableInfo {
  name: string;
  rows: number;
  columns: ColumnInfo[];
}

export type ImportOutcome =
  | {
      status: "imported";
      path: string;
      /** The workbook sheet, or the table of a SQL dump with several; null otherwise. */
      sheet: string | null;
      table: string;
      rows: number;
      /** The text encoding of a CSV file or SQL dump; null for workbooks. */
      encoding: "UTF-8" | "Latin-1" | "UTF-16" | null;
      /** Sheet columns kept as text because some of their values aren't numbers or dates. */
      textColumns: string[];
    }
  | { status: "failed"; path: string; sheet: string | null; error: string };

export interface PlannedTable {
  path: string;
  /** The workbook sheet, or the table of a SQL dump with several; null otherwise. */
  sheet: string | null;
  /** Empty when the file can't be imported; `error` then says why. */
  table: string;
  error: string | null;
  /** A table of this name exists and would be replaced. */
  replaces: boolean;
  /** Another file or sheet of the same import gets the same table name; the later one wins. */
  collides: boolean;
}

export interface ImportPlan {
  prefix: string;
  files: PlannedTable[];
}

export interface ImportResult {
  outcomes: ImportOutcome[];
  /** Set when the files were imported but the foreign keys couldn't be put back. */
  keysError: string | null;
}

export interface Relation {
  table: string;
  column: string;
  refTable: string;
  refColumn: string;
}

export interface RelationStatus extends Relation {
  /** True when the database holds the foreign key. */
  hasKey: boolean;
  /** Why the relation can't be a foreign key; null when it can. */
  problem: string | null;
}

export interface RelationsOverview {
  relations: RelationStatus[];
  suggestions: Relation[];
}

/** A field the table has no column for is null; a required one it couldn't find is "". */
export interface FlatColumns {
  id: string;
  name: string;
  ffa: string;
  street: string | null;
  postalCode: string | null;
  city: string | null;
}

/** Where a list of cinemas comes from: one table with a column per field, or a VS dump. */
export type TheaterSource =
  | { kind: "flat"; table: string; columns: FlatColumns }
  | { kind: "vs"; theater: string; address: string; city: string };

/** A note for the assistant, which keeps no memory between sessions. */
export interface KnowledgeEntry {
  id: number;
  topic: string;
  text: string;
  by: DecidedBy;
  /** UTC, minutes. */
  at: string;
}

export interface ReferenceSource {
  name: string;
  tables: TheaterSource[];
}

export interface ReferenceSourceSummary extends ReferenceSource {
  cinemas: number;
  withNumber: number;
  distinctNumbers: number;
  /** UTC, minutes; null before the first load. */
  loadedAt: string | null;
  missingTables: string[];
}

export type ReferenceIssueKind = "invalidNumber" | "unusualNumber" | "numberReused" | "numberDisputed" | "cinemaDisputed";

export interface IssueSide {
  source: string;
  id: string;
  name: string;
  street: string;
  postalCode: string;
  city: string;
  /** The number as the source wrote it. */
  ffa: string;
}

/** aRight: a's row is right and b's wrong; bothRight: neither row is wrong. */
export type IssueVerdict = "aRight" | "bRight" | "bothRight" | "unclear";

/** A person's settles the difference; the assistant's changes nothing until a person confirms it. */
export interface IssueAssessment {
  verdict: IssueVerdict;
  note: string | null;
  by: DecidedBy;
  confirmed: boolean;
}

export interface ReferenceIssue {
  /** Names the difference in the commands. */
  key: string;
  kind: ReferenceIssueKind;
  /** Null for invalidNumber and cinemaDisputed. */
  ffaNr: number | null;
  detail: string;
  a: IssueSide;
  /** Null for invalidNumber and unusualNumber. */
  b: IssueSide | null;
  /** A confirmed assessment settled it: its own, or one that found a side's row wrong. */
  settled: boolean;
  assessment: IssueAssessment | null;
}

/** What helps to assess one difference. */
export interface ReferenceIssueDetails {
  issue: ReferenceIssue;
  /** The side's rows, per table of its source that has the cinema. */
  a: DetailSourceRows[];
  b: DetailSourceRows[];
  numbers: DetailNumber[];
  /** Reference rows with another number that look like the cinema of a side. */
  related: (IssueSide & { side: "a" | "b"; relation: "same" | "sameAddress" | "sameName" })[];
}

export interface ReferenceOverview {
  sources: ReferenceSourceSummary[];
  numbers: { total: number; confirmed: number; single: number; disputed: number };
  issues: ReferenceIssue[];
}

/** What the fill does with one theater's FFA number. */
export type FillStatus = "hasNumber" | "differs" | "auto" | "review" | "none" | "closed";

export type FillDecision = { kind: "accept"; ffaNr: number } | { kind: "reject" };

/** The assistant's choice where it may not accept a number; never exported, a person accepts it or not. */
export type FillSuggestion = { kind: "suggest"; ffaNr: number };

export type DecidedBy = "person" | "assistant";

/** A stored decision. The assistant's counts at once and stays unconfirmed until a person confirms it. */
export type FillRowDecision = (FillDecision | FillSuggestion) & {
  by: DecidedBy;
  note: string | null;
  confirmed: boolean;
  /** UTC, when it was decided or confirmed; null for older decisions. */
  at: string | null;
};

/** theaterRight: the theater's own number looks right; referenceRight: the reference's does. */
export type AssessmentVerdict = "theaterRight" | "referenceRight" | "unclear";

/** What someone thinks of a difference; no number changes. */
export interface FillAssessment {
  verdict: AssessmentVerdict;
  note: string | null;
  by: DecidedBy;
  confirmed: boolean;
  at: string | null;
}

export interface FillCounts {
  theaters: number;
  hasNumber: number;
  differs: number;
  auto: number;
  review: number;
  none: number;
  /** Theaters the customer's data marks as closed; they are left alone. */
  closed: number;
  accepted: number;
  rejected: number;
  /** Decisions for theaters that have a number now, or that the last run didn't read, and assessments for theaters that no longer differ. */
  obsolete: number;
  /** The numbers the export writes. */
  toFill: number;
  /** Of toFill, the numbers the assistant accepted and no person confirmed. */
  toFillAssistant: number;
  /** The assistant's unconfirmed decisions on review rows, without its suggestions. */
  assistantDecisions: number;
  /** The assistant's suggestions on review rows, waiting for a person to accept them or not. */
  assistantSuggestions: number;
  /** The assistant's unconfirmed assessments of current differences. */
  assistantAssessments: number;
  /** Assessments of current differences. */
  assessed: number;
}

/** The auto rules applied to the theaters that already have a number. */
export interface FillCheck {
  known: number;
  correct: number;
  wrong: number;
  undecided: number;
}

export interface FillCustomer {
  customer: string;
  source: TheaterSource;
  /** UTC, minutes; null before the first run. */
  ranAt: string | null;
  /** Set when the customer's tables are missing; the counts are then from the last run. */
  problem: string | null;
  /** Set when the reference changed since the last run. */
  outdated: string | null;
  /** Equal for two runs that read the same theaters and decided them alike; null before the first run. */
  runStamp: string | null;
  counts: FillCounts;
  check: FillCheck;
}

export type FillVerdict = "same" | "sameAddress" | "sameName";

export interface FillCandidate {
  ffaNr: number;
  verdict: FillVerdict;
  score: number;
  numberStatus: "confirmed" | "single" | "disputed";
  source: string;
  id: string;
  name: string;
  street: string;
  postalCode: string;
  city: string;
}

export interface FillRow {
  theaterId: string;
  name: string;
  street: string;
  postalCode: string;
  city: string;
  /** Null for no number, and for a value that isn't a number (status differs). */
  currentFfa: number | null;
  status: FillStatus;
  reason: string | null;
  proposedFfa: number | null;
  /** Another theater of the customer already has the proposed number. */
  numberInUse: boolean;
  /** The customer's theaters that hold the proposed number; empty when none. */
  numberHolders: string[];
  decision: FillRowDecision | null;
  assessment: FillAssessment | null;
  candidates: FillCandidate[];
  /** For a differs theater: the reference rows that have its own number, outside the customer's own table. */
  referenceHolders: IssueSide[];
}

/** One table's part of a source row: column and value, NULL, empty text, and binary values left out. */
export interface DetailRecordPart {
  table: string;
  fields: { column: string; value: unknown }[];
}

/** The rows of a source table with one ID; each row is its parts (for a VS dump the theater, address, and town). */
export interface DetailSourceRows {
  table: string | null;
  /** How many rows have the ID; `rows` holds the first ten. */
  total: number;
  rows: DetailRecordPart[][];
  /** Why the rows can't be shown, such as a deleted table. */
  problem: string | null;
}

export interface DetailNumber {
  ffaNr: number;
  /** Null when the reference no longer has the number. */
  status: "confirmed" | "single" | "disputed" | null;
  /** Every reference row with the number. */
  holders: DetailCinema[];
  issues: {
    key: string;
    kind: ReferenceIssueKind;
    detail: string;
    /** False for a difference about one row, which can't be assessed. */
    betweenTwoCinemas: boolean;
    assessment: IssueAssessment | null;
  }[];
}

/** A reference row with its rows in every table of its source, such as SHARC's hall sheet. */
export interface DetailCinema extends IssueSide {
  rows: DetailSourceRows[];
}

export interface DetailNearMiss {
  ffaNr: number;
  source: string;
  id: string;
  name: string;
  street: string;
  postalCode: string;
  city: string;
  nameScore: number;
  streetScore: number;
  /** Its rows in every table of its source. */
  rows: DetailSourceRows[];
}

/** One sentence on what stands out in the rows of a theater's details. */
export interface DetailFact {
  kind: "hallNumbers" | "sharedIdentifier" | "numberElsewhere" | "sourceNote";
  text: string;
}

export interface DetailOtherTheater {
  theaterId: string;
  name: string;
  street: string;
  postalCode: string;
  city: string;
  currentFfa: number | null;
  /** The number the run or an accepted decision gives it. */
  getsFfa: number | null;
  status: FillStatus;
  relation: "candidateNumber" | "getsCandidateNumber" | "same" | "sameAddress";
}

/** The context of one theater of the fill, for reading before a decision. */
export interface FillDetails {
  customer: string;
  theaterId: string;
  theater: DetailSourceRows;
  row: FillRow;
  /** In the order of `row.candidates`. */
  candidates: { ffaNr: number; source: string; id: string; sourceRows: DetailSourceRows }[];
  numbers: DetailNumber[];
  nearMisses: DetailNearMiss[];
  otherTheaters: DetailOtherTheater[];
  facts: DetailFact[];
  /** The keys of the open differences that dispute a candidate's number. */
  blocking: string[];
}

/** Where the export writes; defaults dbo.Theater, TheaterID, FFANr. */
export interface ExportTarget {
  table: string;
  idColumn: string;
  ffaColumn: string;
}

export interface ExportResult {
  /** The paths written. */
  script: string;
  undoScript: string;
  report: string;
  /** The rows of the view matchduck_fill_conflicts for the customer. */
  conflicts: string;
  /** The customer's decisions file. */
  decisions: string;
  /** All fills, the assistant's unconfirmed ones included. */
  filled: number;
  /** Fills the assistant accepted and no person confirmed. */
  filledAssistant: number;
  differs: number;
  reviewOpen: number;
  rejected: number;
  noMatch: number;
  closed: number;
}

/** A copy of `fill.json` or `reference.json` in the data folder's `backups`. */
export interface Backup {
  name: string;
  kind: "fill" | "reference";
  /** UTC, as `2026-12-11T14:11:00Z`. */
  savedAt: string;
  /** Customers in a fill backup, sources in a reference backup. */
  customers: number;
  /** Decisions and assessments in a fill backup, assessments in a reference backup. */
  decisions: number;
}

/** What `saveDecisions` wrote. */
export interface SavedDecisions {
  file: string;
  decisions: number;
  assessments: number;
}

/** preview changes nothing; fileWins replaces a local entry with the file's; keepMine adds only where there is none. */
export type LoadMode = "preview" | "fileWins" | "keepMine";

export interface LoadCounts {
  inFile: number;
  new: number;
  /** Equal to the local entry, apart from its time. */
  same: number;
  conflicts: number;
  skipped: number;
}

/** An entry of a file that wasn't added, with the reason. */
export interface SkippedEntry {
  theaterId: string;
  what: "decision" | "assessment";
  reason: string;
}

/** A theater whose number in the script differs from the file's. */
export interface ResultDifference {
  theaterId: string;
  name: string;
  inFile: number | null;
  here: number | null;
}

export interface LoadReport {
  customer: string;
  savedAt: string;
  mode: LoadMode;
  decisions: LoadCounts;
  assessments: LoadCounts;
  skipped: SkippedEntry[];
  /** One sentence each, when the app version, the reference, or the run differs from the file's. */
  warnings: string[];
  /** For a preview, as they would be after fileWins. */
  resultDifferences: ResultDifference[];
  customerSummary: FillCustomer;
}

// Task 10 (transfer.rs): the reference file and the customer package, coded against the brief.

export type TransferKind = "matchduckReference" | "matchduckCustomer";

export interface TransferTable {
  name: string;
  rows: number;
}

export interface ReferenceManifest {
  kind: "matchduckReference";
  format: number;
  appVersion: string;
  createdAt: string;
  referenceStamp: string | null;
  numbers: { confirmed: number; single: number; disputed: number };
  tables: TransferTable[];
}

export interface CustomerManifest {
  kind: "matchduckCustomer";
  format: number;
  appVersion: string;
  createdAt: string;
  /** The customer's entry of fill.json. */
  customer: { name: string; decisions?: Record<string, unknown>; assessments?: Record<string, unknown> };
  referenceStamp: string | null;
  runStamp: string | null;
  counts: Partial<FillCounts>;
  tables: TransferTable[];
}

/** What `inspectTransferFile` finds in a file; it changes nothing. */
export interface TransferPreview {
  kind: TransferKind;
  createdAt: string;
  appVersion: string;
  tables: (TransferTable & { replaces: boolean })[];
  /** Reference file: what this app has now and loses. */
  replacesReference: { sources: string[]; assessments: number } | null;
  /** Reference file: the sources it brings. */
  sources: string[];
  /** Customer package. */
  customer: string | null;
  counts: FillCounts | null;
  /** Decisions and assessments. */
  decisionsInFile: number;
  /** Customer package: the decisions and assessments the customer has here; they are kept. */
  decisionsHere: number;
  warnings: string[];
}

export interface TransferResult {
  kind: TransferKind;
  warnings: string[];
  reference: ReferenceOverview | null;
  /** Reference file: customers whose run is outdated now. */
  outdatedCustomers: string[];
  customer: FillCustomer | null;
  /** Customer package: the manifest's decisions that weren't added. */
  skipped: SkippedEntry[];
}

// End of task 10.

/** One choice of a SelectMenu. `hint` is shown dimmed after the label, `title` on hover. */
export interface SelectOption {
  value: string;
  label: string;
  hint?: string;
  title?: string;
  disabled?: boolean;
}

/** A headed section of a SelectMenu's list. */
export interface SelectGroup {
  label: string;
  options: SelectOption[];
}

/** One action of an ActionMenu. `title` is shown on hover; `separated` draws a line above the item. */
export interface MenuItem {
  label: string;
  action: () => void;
  icon?: Component;
  title?: string;
  disabled?: boolean;
  danger?: boolean;
  separated?: boolean;
}
