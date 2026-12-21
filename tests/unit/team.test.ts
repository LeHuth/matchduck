import { webcrypto } from "node:crypto";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mount, flushPromises } from "@vue/test-utils";
import FillFocus from "../../src/components/FillFocus.vue";
import { api } from "../../src/api";
import { confirmFill, openFillFocus, closeFillFocus, state } from "../../src/store";
import type { FillCustomer, FillRow } from "../../src/types";
import { invoke } from "@tauri-apps/api/core";
import {
  connectTeam, disconnectTeam, discardBlocked, queueDecision, suggestions, team,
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
