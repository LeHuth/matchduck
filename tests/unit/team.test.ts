import { webcrypto } from "node:crypto";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import FillFocus from "../../src/components/FillFocus.vue";
import { api } from "../../src/api";
import { confirmFill, openFillFocus, closeFillFocus, state } from "../../src/store";
import type { FillCustomer, FillRow } from "../../src/types";
import { invoke } from "@tauri-apps/api/core";
import {
  chooseReference, selectTeamCustomer, connectTeam, disconnectTeam, discardBlocked, peerEvidence, queueDecision, suggestions, team,
} from "../../src/team";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const call = vi.mocked(invoke);
const event = {
  customer: "A", theaterId: "7", actor: "Anna", name: "Gloria", id: 1, revision: 1,
  action: "accept", ffa: 4567, targets: [{ customer: "B", theaterId: "43" }],
};
const data = { events: [event], cursor: 1, online: 2, directoryRevision: 1 };
beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal("crypto", webcrypto);
  localStorage.clear();
  call.mockReset().mockResolvedValue(undefined).mockResolvedValueOnce("office-cert").mockResolvedValueOnce(data);
});
afterEach(async () => {
  await disconnectTeam();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test("suggestions follow linked targets and disappear after a reversal", async () => {
  await connectTeam("Lars", "office", "code");
  expect(suggestions("B","43")[0].event.ffa).toBe(4567);
  expect(suggestions("B","7")).toEqual([]);
  expect(suggestions("A")).toEqual([]);
  call.mockResolvedValueOnce({ ...data, events: [{...event, revision: 2, action: "clear"}] });
  await vi.advanceTimersByTimeAsync(2000);
  expect(suggestions("B")).toEqual([]);
});

test("Focus shows disputed peer decisions without offering them", async () => {
  await connectTeam("Lars", "office", "code");
  const disputed = { ...event, revision: 2, ffa: null, targets: [], evidence: { ffa: 4567, disputed: true, targets: event.targets } };
  call.mockResolvedValueOnce({ ...data, events: [disputed] });
  await vi.advanceTimersByTimeAsync(2000);
  expect(suggestions("B")).toEqual([]);
  state.fill.selected = "B";
  state.fill.rows = { review: [{
    theaterId: "43", name: "Gloria", decision: null, candidates: [], referenceHolders: [], status: "review",
    reason: null, currentFfa: null, proposedFfa: null, numberInUse: false, numberHolders: [],
    street: "", city: "", postalCode: "", assessment: null,
  } as FillRow] };
  openFillFocus();
  const reference = vi.spyOn(api, "referenceOverview").mockResolvedValue(state.reference);
  const save = vi.spyOn(api, "focusDecision");
  const focus = mount(FillFocus);
  try {
    expect(focus.get(".team-evidence").text()).toContain("4567");
    expect(focus.get(".team-evidence").text()).toContain("Anna for A (Gloria)");
    expect(focus.find(".team-evidence button").exists()).toBe(false);
    expect(focus.find(".team-offer").exists()).toBe(false);
    document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "y", bubbles: true }));
    await flushPromises();
    expect(save).not.toHaveBeenCalled();
    call.mockResolvedValueOnce({ ...data, events: [{ ...event, revision: 3, action: "clear", ffa: null, targets: [] }] });
    await vi.advanceTimersByTimeAsync(2000);
    expect(peerEvidence("B", "43")).toEqual([]);
  } finally {
    focus.unmount();
    closeFillFocus();
    reference.mockRestore();
    save.mockRestore();
  }
});

test("offline retry retains event ID, revision and pairing scope", async () => {
  await connectTeam("Lars", "office", "secret");
  queueDecision("A", "7", null);
  const pending = { ...team.pending[0] };
  expect(pending.revision).toBe(1);
  expect(JSON.stringify(localStorage)).not.toContain("secret");
  call.mockResolvedValueOnce(data).mockRejectedValueOnce(Error("offline"));
  await vi.advanceTimersByTimeAsync(2000);
  expect(team.connected).toBe(false);
  await disconnectTeam();
  call.mockResolvedValueOnce("other-cert").mockResolvedValueOnce(data);
  await connectTeam("Lars", "other", "different");
  expect(team.pending).toHaveLength(0);
  await disconnectTeam();
  call.mockResolvedValueOnce("office-cert").mockResolvedValueOnce(data)
    .mockResolvedValueOnce({ event: {...event, revision: 2, action: "clear"} });
  await connectTeam("Lars", "office", "changed-password");
  expect(call).toHaveBeenLastCalledWith("team_request", {command: pending});
  expect(team.pending).toHaveLength(0);
});

test("conflicts stop replay until the reviewer discards dependent edits", async () => {
  await connectTeam("Lars", "office", "code");
  queueDecision("A", "7", null);
  queueDecision("A", "7", null);
  queueDecision("B", "43", null);
  call.mockResolvedValueOnce(data).mockResolvedValueOnce({error:"stale",conflict:true});
  await vi.advanceTimersByTimeAsync(2000);
  expect(team.blocked).toBe("stale");
  discardBlocked();
  expect(team.pending.map(p=>p.theaterId)).toEqual(["43"]);
});

test.each(["accept", "reject"] as const)("confirming an AI %s sends one team decision after save", async (kind) => {
  await connectTeam("Lars", "office", "code");
  const decision = { kind, ffaNr: 4567, by: "assistant", confirmed: false, note: null, at: null };
  state.fill.selected = "A";
  state.fill.rows = { review: [{
    theaterId: "7", name: "Gloria", decision, candidates: [], referenceHolders: [], status: "review",
    reason: null, currentFfa: null, proposedFfa: null, numberInUse: false, numberHolders: [],
    street: "", city: "", postalCode: "", assessment: null,
  } as FillRow] };
  openFillFocus("assistant");
  const reference = vi.spyOn(api, "referenceOverview").mockResolvedValue(state.reference);
  const focus = mount(FillFocus);
  const save = vi.spyOn(api, "confirmFillDecisions")
    .mockRejectedValueOnce(Error("save failed"))
    .mockResolvedValue({ customer: "A" } as FillCustomer);
  try {
    expect(await confirmFill(["7"])).toBe("save failed");
    expect(team.pending).toHaveLength(0);
    if (kind === "accept") await focus.get(".decision button").trigger("click");
    else document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "y", bubbles: true }));
    await flushPromises();
    expect(state.fill.rows.review?.[0].decision?.confirmed).toBe(true);
    expect(await confirmFill(["7"])).toBeNull();
    expect(team.pending).toHaveLength(1);
    const command = { ...team.pending[0] };
    expect(command).toMatchObject({
      type: "decide", name: "Lars", customer: "A", theaterId: "7",
      revision: 1, action: kind, ffa: kind === "accept" ? 4567 : null,
    });
    call.mockResolvedValueOnce(data).mockResolvedValueOnce({ event: { ...event, revision: 2 } });
    await vi.advanceTimersByTimeAsync(2000);
    expect(call).toHaveBeenLastCalledWith("team_request", { command });
    expect(team.pending).toHaveLength(0);
  } finally {
    focus.unmount();
    closeFillFocus();
    reference.mockRestore();
    save.mockRestore();
  }
});

test("shared references use the directory revision and clear on customer switch", async () => {
  selectTeamCustomer("B");
  const option = { uuid: "one", theater: "43", source: "Ref", ffa: 2831, name: "Gloria", address: "Berlin" };
  call.mockReset().mockResolvedValueOnce("cert").mockResolvedValueOnce({ ...data, references: [option] });
  await connectTeam("Lars", "office", "code");
  call.mockResolvedValueOnce({ revision: 2 });
  await chooseReference(team.references[0]);
  expect(call).toHaveBeenLastCalledWith("team_request", { command: {
    type: "reference", name: "Lars", customer: "B", source: "one", revision: 1, ffa: 2831,
  } });
  const next = { ...data, directoryRevision: 2, references: [], referenceHints: [option] };
  call.mockResolvedValueOnce(next).mockResolvedValueOnce(next);
  await vi.advanceTimersByTimeAsync(2000);
  expect(team.referenceHints[0].ffa).toBe(2831);
  selectTeamCustomer(null);
  expect(team.referenceHints).toEqual([]);
});

test.each(["click", "key", "conflict", "AI"])("Focus handles team offers via %s", async (mode) => {
  await connectTeam("Lars", "office", "code");
  const row = {
    theaterId: "43", name: "Gloria", candidates: [], referenceHolders: [], status: "review",
    reason: null, currentFfa: null, proposedFfa: null, numberInUse: false, numberHolders: [],
    street: "", city: "", postalCode: "", assessment: null,
    decision: mode === "AI" ? { kind: "suggest", ffaNr: 5432, by: "assistant", confirmed: false, note: null, at: null } : null,
  } as FillRow;
  state.fill.selected = "B";
  state.fill.rows = { review: [row] };
  openFillFocus();
  const reference = vi.spyOn(api, "referenceOverview").mockResolvedValue(state.reference);
  const save = vi.spyOn(api, "focusDecision").mockResolvedValue({
    customer: { customer: "B" } as FillCustomer,
    row: { ...row, decision: { kind: "accept", ffaNr: 4567, by: "person", confirmed: true, note: null, at: null } },
  });
  const focus = mount(FillFocus);
  try {
    expect(focus.get(".team-offer").text()).toContain("Anna for A");
    if (mode === "conflict") {
      call.mockResolvedValueOnce({ ...data, events: [{ ...event, customer: "C", id: 2, ffa: 5678 }] });
      await vi.advanceTimersByTimeAsync(2000);
      expect(focus.findAll(".team-offer button")).toHaveLength(2);
      expect(focus.find(".team-offer kbd").exists()).toBe(false);
    }
    if (mode === "click") await focus.get(".team-offer button").trigger("click");
    else document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "y", bubbles: true }));
    await flushPromises();
    if (mode === "conflict") expect(save).not.toHaveBeenCalled();
    else {
      expect(save).toHaveBeenCalledWith("B", "43", { kind: "accept", ffaNr: mode === "AI" ? 5432 : 4567 });
      expect(team.pending).toHaveLength(1);
    }
  } finally {
    focus.unmount();
    closeFillFocus();
    reference.mockRestore();
    save.mockRestore();
  }
});
