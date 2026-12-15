import { beforeEach, expect, test, vi } from "vitest";
import { api } from "../../src/api";
import { assessFill, confirmFill, decideFill, focusDecision, openFillDetails, selectFillCustomer, state } from "../../src/store";
import type { FillCustomer, FillRow } from "../../src/types";

function row(name: string): FillRow {
  return {
    theaterId: "7", name, street: "", city: "", postalCode: "", currentFfa: null,
    status: "review", reason: null, proposedFfa: null, numberInUse: false, numberHolders: [],
    candidates: [], assessment: null, referenceHolders: [],
    decision: { kind: "reject", by: "assistant", confirmed: false, note: name, at: null },
  };
}

const fill = state.fill;
beforeEach(() => {
  fill.selected = "A";
  fill.customers = [];
  fill.tab = "review";
  fill.rows = { review: [row("First")] };
  fill.details = null;
  fill.preview = null;
  vi.spyOn(api, "fillRows").mockResolvedValue([row("Second")]);
});

test.each(["decision", "assessment", "focus", "confirmation"] as const)(
  "a late %s cannot modify another customer's theater with the same ID",
  async (operation) => {
    // Only the name is used to update the cached customer summary.
    const customer = { customer: "A" } as FillCustomer;
    const result = { row: row("First"), customer };
    const pending = Promise.withResolvers<void>();
    const response = pending.promise.then(() => result);
    vi.spyOn(api, "decideFill").mockReturnValue(response);
    vi.spyOn(api, "assessFillDifference").mockReturnValue(response);
    vi.spyOn(api, "focusDecision").mockReturnValue(response);
    vi.spyOn(api, "confirmFillDecisions").mockReturnValue(response.then(value => value.customer));

    const save = {
      decision: () => decideFill("7", { kind: "reject" }),
      assessment: () => assessFill("7", null),
      focus: () => focusDecision("7", null),
      confirmation: () => confirmFill(["7"]),
    }[operation]();

    selectFillCustomer("B");
    await vi.waitFor(() => expect(fill.rows.review?.[0]?.name).toBe("Second"));
    fill.preview = "B's preview";
    pending.resolve();
    expect(await save).toBeNull();
    expect(fill.rows.review).toEqual([row("Second")]);
    expect(fill.preview).toBe("B's preview");
  },
);

test("a late details error cannot appear in the next customer's dialog", async () => {
  const old = Promise.withResolvers<never>();
  vi.spyOn(api, "fillDetails").mockReturnValueOnce(old.promise).mockReturnValueOnce(new Promise(() => {}));
  const first = openFillDetails("7");
  selectFillCustomer("B");
  void openFillDetails("7");
  old.reject(new Error("A's details failed"));
  await first;
  expect(fill.details?.error).toBeNull();
});
