import type { SelectGroup, TableInfo } from "./types";

/** A table as the sidebar and the table pickers show it: in the group of its source prefix, under a short label. */
export interface TableEntry {
  table: TableInfo;
  /** The name without the prefix, `dbo`, and the import date, e.g. `Theater` for `tobis_dbo_Theater_2026_12_10_123621`. */
  label: string;
  /** The date (and time) in the name, e.g. `2026-12-10 12:36`; empty when there is none. */
  stamp: string;
}

export interface TableGroup {
  /** The source prefix: what comes before the first `_` of the name. */
  name: string;
  /** matchduck's own tables (`matchduck_*`); shown last and collapsed at first. */
  internal: boolean;
  entries: TableEntry[];
}

const INTERNAL = "matchduck";
const DATE = /(?:^|_)(\d{4})_(\d{2})_(\d{2})(?:_(\d{2})(\d{2})(\d{2})?)?(?=_|$)/;

export function groupOf(name: string): string {
  const cut = name.indexOf("_");
  return cut > 0 ? name.slice(0, cut) : "";
}

export function describeTable(table: TableInfo): TableEntry {
  const group = groupOf(table.name);
  let rest = group ? table.name.slice(group.length + 1) : table.name;
  let stamp = "";
  const date = DATE.exec(rest);
  if (date) {
    const [, year, month, day, hour, minute] = date;
    stamp = `${year}-${month}-${day}${hour ? ` ${hour}:${minute}` : ""}`;
    rest = rest.slice(0, date.index) + rest.slice(date.index + date[0].length);
  }
  const parts = rest.split("_").filter((part) => part !== "");
  // A SQL dump's schema, and the prefix repeated at the end, say nothing the group doesn't.
  if (parts.length > 1 && parts[0].toLowerCase() === "dbo") parts.shift();
  if (parts.length > 1 && parts[parts.length - 1].toLowerCase() === group.toLowerCase()) parts.pop();
  return { table, label: parts.join("_") || table.name, stamp };
}

/** Groups by source prefix, sorted by name; tables without a prefix go into a group named "". */
export function groupTables(tables: TableInfo[]): TableGroup[] {
  const groups = new Map<string, TableGroup>();
  for (const table of tables) {
    const name = groupOf(table.name);
    const key = name.toLowerCase();
    let group = groups.get(key);
    if (!group) groups.set(key, (group = { name, internal: key === INTERNAL, entries: [] }));
    group.entries.push(describeTable(table));
  }
  const byText = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: "base", numeric: true });
  for (const group of groups.values()) {
    // Newest import first among tables of the same label.
    group.entries.sort((a, b) => byText(a.label, b.label) || byText(b.stamp, a.stamp));
  }
  return [...groups.values()].sort(
    (a, b) => Number(a.internal) - Number(b.internal) || Number(!a.name) - Number(!b.name) || byText(a.name, b.name),
  );
}

/** True when the table's name, label, or group contains every word of `filter`, case ignored. */
export function matchesFilter(entry: TableEntry, filter: string): boolean {
  const words = filter.toLowerCase().split(/\s+/).filter(Boolean);
  const haystack = `${entry.table.name} ${entry.label}`.toLowerCase();
  return words.every((word) => haystack.includes(word));
}

/**
 * The tables as SelectMenu sections, one per source prefix, under their short labels with the import date
 * as hint; each value is the full table name. `current` stays choosable when its table no longer exists,
 * so editing shows what's stored.
 */
export function tableSelectGroups(tables: TableInfo[], current?: string | null): SelectGroup[] {
  const groups: SelectGroup[] = groupTables(tables).map((group) => ({
    label: group.name || "other",
    options: group.entries.map((entry) => ({
      value: entry.table.name,
      label: entry.label,
      hint: entry.stamp || undefined,
      title: entry.table.name,
    })),
  }));
  if (current && !tables.some((table) => table.name === current)) {
    groups.push({ label: "missing", options: [{ value: current, label: current, title: `${current} no longer exists` }] });
  }
  return groups;
}
