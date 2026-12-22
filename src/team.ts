import { invoke } from "@tauri-apps/api/core";
import { reactive, shallowReactive } from "vue";
import type { FillRowDecision } from "./types";

type Target = { customer: string; theaterId: string };
type Change = Target & { action: "accept" | "reject" | "clear"; ffa: number | null };
interface TeamEvent extends Change {
  id: number;
  actor: string;
  cinema: string | null;
  name: string;
  previousFfa: number | null;
  at: string;
  revision: number;
  targets: Target[];
  /** An accepted number without an approved reference behind it, to show but never to offer. */
  evidence?: { ffa: number; disputed: boolean; targets: Target[] };
}
interface Pending extends Change {
  type: "decide";
  name: string;
  eventId: string;
  revision: number;
}
type Reference = { uuid: string; theater: string; name: string; address: string; source: string; ffa: number };
type ReferenceHint = Pick<Reference, "theater" | "name" | "ffa">;
type Poll = { referenceHints?: ReferenceHint[]; references?: Reference[]; hasMore: boolean; directoryRevision: number; online: number; events: TeamEvent[]; cursor: number; error?: string };
type Reply = { event?: TeamEvent; error?: string; conflict?: boolean };
export const team = reactive({
  active: false, connected: false, busy: false, online: 0,
  name: "", address: "", error: "", blocked: "", storageError: "",
  referenceHints: [] as ReferenceHint[],
  references: [] as Reference[],
  pending: [] as Pending[],
});
const latest = shallowReactive(new Map<string, TeamEvent>());
let storageKey = "";
let referenceRevision: number | undefined;
let directoryRevision: number | undefined;
let cursor = 0;
let customer = "";
let timer: ReturnType<typeof setTimeout> | undefined;
const key = (t: Target) => JSON.stringify([t.customer.toLowerCase(), t.theaterId]);

export function selectTeamCustomer(value: string | null) {
  if (customer !== (value ?? "")) { team.references = []; team.referenceHints = []; referenceRevision = undefined; }
  customer = value ?? "";
}

export function suggestions(current: string | null, theaterId?: string) {
  if (!current || !team.active) return [];
  return [...latest.values()].flatMap(event =>
    event.action === "accept" && event.ffa != null && event.customer.toLowerCase() !== current.toLowerCase()
      ? (event.targets ?? []).filter(t => t.customer.toLowerCase() === current.toLowerCase()
          && (!theaterId || t.theaterId === theaterId)).map(t => ({ target: t.theaterId, event }))
      : []
  ).sort((a,b) => b.event.id - a.event.id);
}

export function peerEvidence(current: string | null, theaterId?: string) {
  if (!current || !team.active) return [];
  return [...latest.values()].flatMap(event => {
    const { evidence } = event;
    if (!evidence) return [];
    return evidence.targets.filter(t => t.customer.toLowerCase() === current.toLowerCase()
      && (!theaterId || t.theaterId === theaterId)).map(t => ({ target: t.theaterId, event, evidence }));
  }).sort((a,b) => b.event.id - a.event.id);
}

function remember(event: TeamEvent) {
  if ((latest.get(key(event))?.revision ?? -1) < event.revision) latest.set(key(event), event);
}

function persist() {
  try {
    localStorage.setItem(storageKey, JSON.stringify(team.pending));
    team.storageError = "";
  } catch {
    team.storageError = "Cannot save the team queue. Keep this window open until it has synced.";
  }
}

// Called only after the local save. Each queued edit depends on its predecessor,
// including when its acknowledgement was lost during a disconnect.
export function queueDecision(customer: string, theaterId: string, decision: FillRowDecision | null) {
  if (!team.active) return;
  const id = key({ customer, theaterId });
  const previous = [...team.pending].reverse().find(item => key(item) === id);
  const revision = previous ? previous.revision + 1 : latest.get(id)?.revision ?? 0;
  team.pending.push({
    type: "decide", name: team.name, customer, theaterId, eventId: crypto.randomUUID(), revision,
    action: decision?.kind === "accept" || decision?.kind === "reject" ? decision.kind : "clear",
    ffa: decision?.kind === "accept" ? decision.ffaNr : null,
  });
  persist();
}

export function discardBlocked() {
  const item = team.pending[0];
  if (!item || !team.blocked || team.busy) return;
  team.pending = team.pending.filter(p => key(p) !== key(item));
  team.blocked = "";
  persist();
}

export function currentConflict() {
  const item = team.pending[0];
  return item && latest.get(key(item));
}

async function cycle() {
  if (!team.active || team.busy) return;
  team.busy = true;
  try {
    for (;;) {
      const requested = customer;
      const data = await invoke<Poll>("team_request", {
        command: { type: "poll", name: team.name, customer, after: cursor, references: true, knownRevision: referenceRevision },
      });
      if (data.error) throw Error(data.error);
      if (directoryRevision !== undefined && directoryRevision !== data.directoryRevision) {
        latest.clear();
        cursor = 0;
        directoryRevision = data.directoryRevision;
        continue;
      }
      directoryRevision = data.directoryRevision;
      if (requested === customer && data.references) { team.references = data.references; team.referenceHints = data.referenceHints ?? []; referenceRevision = data.directoryRevision; }
      for (const event of data.events) remember(event);
      cursor = data.cursor;
      team.online = data.online;
      if (!data.hasMore) break;
    }
    team.connected = true;
    team.error = "";
    for (let i = 0; i < 10 && team.pending.length && !team.blocked; i++) {
      const reply = await invoke<Reply>("team_request", { command: { ...team.pending[0] } });
      if (reply.error || !reply.event) {
        team.blocked = reply.error || "Server did not confirm the decision.";
        break;
      }
      remember(reply.event);
      team.pending.shift();
      persist();
    }
  } catch (e) {
    team.error = String(e);
    team.connected = false;
  } finally {
    team.busy = false;
    timer = setTimeout(cycle, team.connected ? 2000 : 5000);
  }
}

export async function connectTeam(name: string, address: string, code: string) {
  if (team.active || team.busy) return;
  team.busy = true;
  try {
    // Keep legacy queues reachable. Password connections use the public certificate
    // so no password digest goes to disk and password changes preserve pending edits.
    const certificate = await invoke<string | null>("team_connect", { address, pairing: code });
    const scope = code.startsWith("md1.") ? code : certificate;
    if (!scope) throw Error("This desktop build needs the office certificate.");
    const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(scope));
    storageKey = "matchduck-team:" + Array.from(new Uint8Array(digest)).join("-") + ":" + name;
    const pending = JSON.parse(localStorage.getItem(storageKey) ?? "[]") as Pending[];
    Object.assign(team, { name, address, active: true, connected: true, pending, error: "", blocked: "" });
  } finally {
    team.busy = false;
  }
  await cycle();
}

export async function disconnectTeam() {
  if (team.busy) return;
  clearTimeout(timer);
  team.references = []; team.referenceHints = [];
  team.active = false;
  team.connected = false;
  latest.clear();
  cursor = 0;
  referenceRevision = undefined;
  directoryRevision = undefined;
  await invoke("team_disconnect");
}

export async function chooseReference(option: Reference) {
  if (team.busy || !team.connected || !team.references.includes(option)) return;
  team.busy = true;
  try {
    const reply = await invoke<Reply>("team_request", {
      command: { type: "reference", name: team.name, customer, source: option.uuid,
        revision: directoryRevision, ffa: option.ffa },
    });
    if (reply.error) throw Error(reply.error);
    team.references = []; team.referenceHints = [];
    latest.clear();
  } finally {
    team.busy = false;
  }
}
