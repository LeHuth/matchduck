import { test as base, expect } from "@playwright/test";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, rm } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { createInterface } from "node:readline";

type App = {
  directory: string;
  url: string;
  call<T = unknown>(command: string, data?: object): Promise<T>;
};

async function freePort() {
  const socket = createServer().listen(0, "127.0.0.1");
  await once(socket, "listening");
  const address = socket.address();
  socket.close();
  await once(socket, "close");
  if (!address || typeof address === "string") throw new Error("Missing local test port");
  return address.port;
}

// Never reuse an existing server. A test may replace or drop its own tables.
export const test = base.extend<{ app: App }>({
  app: async ({ request }, use) => {
    const port = await freePort();
    const url = "http://127.0.0.1:" + port;
    const directory = await mkdtemp(join(tmpdir(), "matchduck-e2e-"));
    const binary = process.platform === "win32" ? "dev-server.exe" : "dev-server";
    const server = spawn(resolve(process.env.CARGO_TARGET_DIR ?? "target", "debug", binary), [
      "--port", String(port), "--data", directory, "--static", "target/frontend-e2e",
    ], { stdio: ["ignore", "pipe", "inherit"] });
    const stopped = once(server, "exit");
    const output = createInterface({ input: server.stdout });
    try {
      await Promise.race([
        new Promise<void>(ready => output.on("line", line => {
          if (line === "listening on " + url) ready();
        })),
        stopped.then(() => { throw new Error("Matchduck exited before startup"); }),
      ]);
      await use({
        directory, url,
        async call(command, data = {}) {
          const response = await request.post(url + "/api/" + command, { data });
          expect(response.ok(), command + ": " + (response.ok() ? "" : await response.text())).toBeTruthy();
          return response.json();
        },
      });
    } finally {
      output.close();
      server.kill();
      await stopped;
      await rm(directory, { recursive: true, force: true });
    }
  },
});

export { expect };

export async function reference(app: App, table = "sharc_kino", name = "SHARC", rows = "(10, 'Orbit', 'Lindenallee 4', 'Musterstadt', '4101')") {
  await app.call("query", { sql: 'CREATE TABLE ' + table + ' AS SELECT * FROM (VALUES ' + rows +
    ') t("Kino ID", "Kino Name", "Straße", Stadt, "FFA ID")' });
  const source = await app.call("suggestTheaterSource", { table });
  await app.call("setReferenceSource", { source: { name, tables: [source] } });
}

export async function fill(app: App, rows = "('1', 'Kinowerk', 'Lindenallee 4', 'Musterstadt', '0')") {
  await reference(app);
  await app.call("query", { sql: "CREATE TABLE kunde AS SELECT * FROM (VALUES " + rows +
    ") t(TheaterID, Theater, Strasse, Ort, FFANr)" });
  const source = await app.call("suggestTheaterSource", { table: "kunde" });
  await app.call("runFill", { customer: "Kunde", source });
}
