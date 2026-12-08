export interface Status {
  duckdbVersion: string;
  dataDir: string;
  databaseFile: string;
  /** The file is opened per command, so other tools can open it in between. */
  shareDatabase: boolean;
  mcpUrl: string | null;
  mcpToken: string | null;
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

export interface CustomerSummary {
  customer: string;
  pairs: number;
  unresolved: number;
  matchedBy: string;
  matchedAt: string;
}

export interface Unresolved {
  customer: string;
  sharcKinoId: string;
  customerTheaterId: string;
  reason: string;
}

export interface MatrixOverview {
  customers: CustomerSummary[];
  unresolved: Unresolved[];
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
