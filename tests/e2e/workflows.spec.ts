import { readFile, writeFile } from "node:fs/promises";
import { expect, fill, reference, test } from "./fixture";
import type { FillRow, ReferenceOverview, ExportResult } from "../../src/types";

const customer = "Kunde";

test("Focus navigation and Undo restore the assistant's decision and explanation", async ({ app, page }) => {
  await fill(app);
  await app.call("decideFill", { customer, theaterId: "1", decision: { kind: "accept", ffaNr: 4101 } });
  // Use the real decisions importer to seed an unconfirmed assistant entry.
  const { file } = await app.call<{ file: string }>("saveDecisions", { customer, directory: app.directory });
  const saved = JSON.parse(await readFile(file, "utf8"));
  const note = "Same address and operator.";
  Object.assign(saved.decisions["1"], { by: "assistant", confirmed: false, note });
  await writeFile(file, JSON.stringify(saved));
  await app.call("loadDecisions", { file, mode: "fileWins" });
  const review = () => app.call<FillRow[]>("fillRows", { customer, status: "review" });
  const original = (await review())[0].decision;
  expect(original).toMatchObject({ by: "assistant", confirmed: false, note });
  await page.goto(app.url);
  await page.getByRole("button", { name: "Fill", exact: true }).click();
  await page.getByRole("button", { name: /Focus mode/ }).click();
  await expect(page.getByText(note)).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByText("That was the last one")).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await expect(page.getByText(note)).toBeVisible();
  await page.keyboard.press("n");
  await expect(page.getByText("That was the last one")).toBeVisible();
  expect((await review())[0].decision).toMatchObject({ kind: "reject", by: "person" });
  await page.getByRole("status").getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText(note)).toBeVisible();
  expect((await review())[0].decision).toEqual(original);

  // The card's Undo is independent of the short-lived notification.
  await page.keyboard.press("n");
  await expect(page.getByText("That was the last one")).toBeVisible();
  await page.keyboard.press("ArrowLeft");
  await page.getByRole("article").getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText(note)).toBeVisible();
  expect((await review())[0].decision).toEqual(original);
});

test("a number already held needs confirmation and Escape cancels the choice", async ({ app, page }) => {
  await fill(app, "('1', 'Orbit', 'Lindenallee 4', 'Musterstadt', '0'), ('2', 'Other', 'Weg 8', 'Bonn', '4101')");
  await page.goto(app.url);
  await page.getByRole("button", { name: "Fill", exact: true }).click();
  await page.getByRole("button", { name: /Focus mode/ }).click();
  const warning = page.getByText(/Give it to this theater as well/);
  await page.keyboard.press("1");
  await expect(warning).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(warning).toBeHidden();
  const review = () => app.call<FillRow[]>("fillRows", { customer, status: "review" });
  expect((await review())[0].decision).toBeNull();
  await page.keyboard.press("1");
  await expect(warning).toBeVisible();
  await page.keyboard.press("Enter");
  await expect(page.getByText("That was the last one")).toBeVisible();
  expect((await review())[0].decision).toMatchObject({ kind: "accept", ffaNr: 4101 });
});

test("a failed refresh preserves the displayed matrix and stored pairs", async ({ app, page }) => {
  await fill(app, "('17', 'Orbit', 'Lindenallee 4', 'Musterstadt', '4101')");
  await page.goto(app.url);
  await page.getByRole("button", { name: "Fill", exact: true }).click();
  const add = async () => {
    await page.getByRole("button", { name: "Share", exact: true }).click();
    await page.getByRole("menuitem", { name: "Add to matrix" }).click();
    await page.getByRole("dialog").getByRole("button", { name: "Add to matrix" }).click();
  };
  await add();
  await expect(page.getByRole("dialog")).toBeHidden();
  const pairs = () => app.call<{ rows: unknown[][] }>("query", { sql: "SELECT * FROM matching_matrix" });
  const before = await pairs();
  expect(before.rows).toEqual([["10", "17"]]);
  await app.call("query", { sql: 'UPDATE sharc_kino SET "FFA ID" = 9999' });
  await add();
  await expect(page.getByRole("dialog")).toContainText("Kunde has no pairs");
  await page.getByRole("button", { name: "Cancel" }).click();
  await page.getByRole("button", { name: "Matrix", exact: true }).click();
  await expect(page.getByRole("cell", { name: "Kunde", exact: true })).toBeVisible();
  expect((await pairs()).rows).toEqual(before.rows);
});

test("settling and reopening a reference dispute changes its counts", async ({ app, page }) => {
  await reference(app);
  await reference(app, "other_kino", "Other", "(20, 'Rialto', 'Gartenweg 1', 'Bonn', '4101')");
  await page.goto(app.url);
  await page.getByRole("button", { name: "Reference", exact: true }).click();
  await page.getByRole("button", { name: "SHARC 10 right" }).click();
  await page.getByRole("button", { name: "Settled 1" }).click();
  const overview = () => app.call<ReferenceOverview>("referenceOverview");
  expect((await overview()).numbers.disputed).toBe(0);
  await page.getByTitle("Remove the assessment; the difference is open again").click();
  await expect(page.getByRole("button", { name: "Open 1" })).toBeVisible();
  expect((await overview()).numbers.disputed).toBe(1);
});

test("exported SQL and decisions include the change made after preview", async ({ app, page }) => {
  await fill(app);
  await page.goto(app.url);
  await page.getByRole("button", { name: "Fill", exact: true }).click();
  await page.getByRole("button", { name: "Preview script" }).click();
  await expect(page.locator("pre.script")).toBeVisible();
  await expect(page.locator("pre.script")).not.toContainText("SET [FFANr] = 4101");
  await page.getByRole("button", { name: /Focus mode/ }).click();
  await expect(page.getByText("Kinowerk", { exact: true })).toBeVisible();
  await page.keyboard.press("1");
  await expect(page.getByText("That was the last one")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Preview script" })).toBeVisible();
  page.once("dialog", dialog => dialog.accept(app.directory));
  const exported = page.waitForResponse(response => response.url().endsWith("/api/exportFill"));
  await page.getByRole("button", { name: "Export", exact: true }).click();
  await expect(page.getByText("Written", { exact: true })).toBeVisible();
  const result: ExportResult = await (await exported).json();
  expect(await readFile(result.script, "utf8")).toContain("SET [FFANr] = 4101");
  expect(JSON.parse(await readFile(result.decisions, "utf8")).decisions["1"]).toMatchObject({ kind: "accept", ffaNr: 4101 });
});

test("Skipped Focus survives reload and excludes untouched and decided theaters", async ({ app, page }) => {
  await fill(app, ["1", "2", "3"].map(id => "('" + id + "', 'Kinowerk', 'Lindenallee 4', 'Musterstadt', '0')").join(","));
  await page.goto(app.url);
  const enterFill = () => page.getByRole("button", { name: "Fill", exact: true }).click();
  await enterFill();
  await page.getByRole("button", { name: /Focus mode 3/ }).click();
  await page.getByRole("button", { name: /Skip/ }).click();
  await page.keyboard.press("Escape");
  await page.reload();
  await enterFill();
  const skipped = page.getByRole("button", { name: "Review skipped (1)", exact: true });
  await skipped.click();
  await expect(page.getByText(/1 of 1 ·/)).toBeVisible();
  await page.keyboard.press("ArrowRight");
  await page.locator(".done-actions").getByRole("button", { name: /Review skipped/ }).click();
  await expect(page.getByRole("article")).toBeVisible();
  await page.keyboard.press("n");
  await expect(page.getByText("That was the last one")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: /Focus mode 2/ })).toBeVisible();
  await expect(skipped).toHaveCount(0);
});
