import { open } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { isTauri } from "./api";

/** Native file picker in Tauri; in a browser the dev server can only read paths typed in. */
export async function pickDataFiles(): Promise<string[]> {
  if (!isTauri) {
    const typed = window.prompt("Path to a CSV file, Excel workbook, or SQL dump, as seen by the dev server:");
    return typed?.trim() ? [typed.trim()] : [];
  }
  const picked = await open({
    multiple: true,
    directory: false,
    filters: [
      { name: "CSV, Excel, and SQL files", extensions: ["csv", "tsv", "txt", "xlsx", "sql"] },
      { name: "All files", extensions: ["*"] },
    ],
  });
  return picked ?? [];
}

/** The reference file and the customer package (`.matchduck`), and the decisions file (`.json`). */
export function teamFileKind(path: string): "transfer" | "decisions" | null {
  const extension = path.split(".").pop()?.toLowerCase();
  if (extension === "matchduck") return "transfer";
  if (extension === "json") return "decisions";
  return null;
}

/** Native picker for one team file in Tauri; in a browser, a path typed in, as the dev server sees it. */
export async function pickTeamFile(): Promise<string | null> {
  if (!isTauri) {
    const typed = window.prompt(
      "Path to a reference file or customer package (.matchduck), or a decisions file (.json), as seen by the dev server:",
    );
    return typed?.trim() || null;
  }
  return await open({
    multiple: false,
    directory: false,
    filters: [{ name: "Reference files, customer packages, and decisions files", extensions: ["matchduck", "json"] }],
  });
}

/** Native folder picker in Tauri; in a browser, a path typed in, as the dev server sees it. */
export async function pickDirectory(prompt = "Folder to write the files to, as seen by the dev server:"): Promise<string | null> {
  if (!isTauri) {
    const typed = window.prompt(prompt);
    return typed?.trim() || null;
  }
  return await open({ directory: true, multiple: false });
}

/** Calls `onDrop` with every file dropped onto the window (Tauri only). */
export async function listenForDroppedFiles(onDrop: (paths: string[]) => void, onHover: (hovering: boolean) => void) {
  if (!isTauri) return;
  await getCurrentWebview().onDragDropEvent((event) => {
    if (event.payload.type === "over" || event.payload.type === "enter") onHover(true);
    else if (event.payload.type === "leave") onHover(false);
    else if (event.payload.type === "drop") {
      onHover(false);
      if (event.payload.paths.length) onDrop(event.payload.paths);
    }
  });
}
