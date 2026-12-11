<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { FileUp, FolderOpen, History } from "lucide-vue-next";
import { isTauri } from "../api";
import { errorMessage, openTeamFile, refreshStatus, setBackupFolder, startImport, setShareDatabase, state, utcTime } from "../store";
import { pickDataFiles, pickDirectory, pickTeamFile } from "../pickFiles";
import BackupsDialog from "../components/BackupsDialog.vue";
import KnowledgeCard from "../components/KnowledgeCard.vue";

const copied = ref(false);
const showBackups = ref(false);

const mcpCommand = computed(() => {
  const status = state.status;
  if (!status?.mcpUrl || !status.mcpToken) return null;
  return `claude mcp add --transport http matchduck ${status.mcpUrl} --header "Authorization: Bearer ${status.mcpToken}"`;
});

async function pickAndImport() {
  await startImport(await pickDataFiles());
}

async function pickAndOpen() {
  const file = await pickTeamFile();
  if (file) await openTeamFile(file);
}

async function chooseBackupFolder() {
  const folder = await pickDirectory("Folder for a second copy of every backup, as seen by the dev server:");
  if (folder) await setBackupFolder(folder);
}

/** The time of the last backup changes with every decision. */
onMounted(async () => {
  try {
    await refreshStatus();
  } catch (error) {
    state.notice = errorMessage(error);
  }
});

async function copyMcpCommand() {
  if (!mcpCommand.value) return;
  await navigator.clipboard.writeText(mcpCommand.value);
  copied.value = true;
}
</script>

<template>
  <div class="start">
    <section class="intro">
      <h1>{{ state.tables.length ? "Pick a table" : "Import CSV or Excel files" }}</h1>
      <p class="muted">
        Each CSV file and each Excel sheet becomes a table, named after the source prefix and the file. Importing a file
        again replaces its tables.
      </p>
      <div>
        <button class="pill active" :disabled="state.importing" @click="pickAndImport">
          <FileUp :size="14" /> Import files…
        </button>
      </div>
      <p v-if="isTauri" class="hint">You can also drop files on the window.</p>
    </section>

    <section class="card">
      <div class="card-header">
        <span class="card-title">Team files</span>
        <span class="spacer" />
        <button class="pill" :disabled="state.teamWorking" @click="pickAndOpen"><FolderOpen :size="13" /> Open a file…</button>
      </div>
      <ul class="team-files">
        <li>
          <strong>Reference file</strong> <span class="mono muted">.matchduck</span>: the FFA numbers that everyone fills
          from. Opening it replaces your reference.
        </li>
        <li>
          <strong>Customer package</strong> <span class="mono muted">.matchduck</span>: one customer's theaters and the
          decisions made so far. Opening it runs the fill for that customer.
        </li>
        <li>
          <strong>Decisions file</strong> <span class="mono muted">.json</span>: one customer's decisions, saved with
          every export. Opening it brings them back.
        </li>
      </ul>
      <p v-if="isTauri" class="hint">You can also drop a file on the window.</p>
    </section>

    <section v-if="state.status" class="card">
      <div class="card-header">
        <span class="card-title">Database</span>
      </div>
      <p class="mono path">{{ state.status.databaseFile }}</p>
      <label class="option">
        <input
          type="checkbox"
          :checked="state.status.shareDatabase"
          @change="setShareDatabase(($event.target as HTMLInputElement).checked)"
        />
        <span>
          Let other tools open the database file
          <span class="muted option-detail">
            <template v-if="state.status.shareDatabase">
              matchduck opens the file only while it works, so tools such as Beekeeper can connect in between.
              Connect them read-only: matchduck can then still read, but imports fail until they disconnect.
            </template>
            <template v-else>
              matchduck keeps the file open and locked, so no other tool can open it while matchduck runs.
            </template>
          </span>
        </span>
      </label>

      <div class="backups">
        <div class="backup-line">
          <span>
            {{ state.status.lastBackupAt ? `Last backup ${utcTime(state.status.lastBackupAt)}` : "No backup yet" }}
            <span class="muted option-detail">
              matchduck backs up your decisions and the reference every 10 minutes of work.
            </span>
          </span>
          <span class="spacer" />
          <button class="pill" @click="showBackups = true"><History :size="13" /> Backups</button>
        </div>
        <div class="backup-line">
          <span>
            Second backup folder:
            <span v-if="state.status.backupFolder" class="mono folder">{{ state.status.backupFolder }}</span>
            <span v-else class="muted">none</span>
            <span class="muted option-detail">
              Every backup is copied there too, for example to a network share, so a broken PC costs no work.
            </span>
          </span>
          <span class="spacer" />
          <button class="pill" @click="chooseBackupFolder">Choose</button>
          <button v-if="state.status.backupFolder" class="pill" @click="setBackupFolder(null)">Remove</button>
        </div>
        <p v-if="state.status.backupProblem" class="warn">{{ state.status.backupProblem }}</p>
      </div>
    </section>

    <section v-if="mcpCommand" class="card">
      <div class="card-header">
        <span class="card-title">Claude Code</span>
      </div>
      <p class="muted">
        Run this once in a terminal to connect Claude Code. In a sandbox that forgets its setup, run it again in every
        new session:
      </p>
      <pre class="mono">{{ mcpCommand }}</pre>
      <button class="pill" @click="copyMcpCommand">{{ copied ? "Copied" : "Copy" }}</button>
    </section>

    <KnowledgeCard v-if="state.status" />

    <p v-if="state.status" class="hint">DuckDB {{ state.status.duckdbVersion }}</p>

    <BackupsDialog v-if="showBackups" @close="showBackups = false" />
  </div>
</template>

<style scoped>
.start {
  display: grid;
  align-content: start;
  gap: var(--space-md);
  max-width: 760px;
  margin: 0 auto;
  padding: var(--space-xl) var(--space-sm);
}

.intro {
  display: grid;
  gap: var(--space-xs);
}

h1 {
  margin: 0;
  font-size: var(--text-card-title);
  letter-spacing: -0.4px;
  font-weight: 500;
}

p {
  margin: 0;
}

.hint {
  color: var(--ink-tertiary);
  font-size: var(--text-caption);
}

.path {
  margin-bottom: var(--space-sm);
  color: var(--ink-subtle);
  overflow-wrap: anywhere;
}

.option {
  display: flex;
  align-items: flex-start;
  gap: var(--space-xs);
  cursor: pointer;
}

.option input {
  margin: var(--space-xxs) 0 0;
}

.option-detail {
  display: block;
  font-size: var(--text-caption);
}

.team-files {
  display: grid;
  gap: var(--space-xxs);
  margin: 0 0 var(--space-xs);
  padding-left: var(--space-lg);
}

.backups {
  display: grid;
  gap: var(--space-sm);
  margin-top: var(--space-md);
  padding-top: var(--space-sm);
  border-top: 1px solid var(--hairline);
}

.backup-line {
  display: flex;
  align-items: flex-start;
  gap: var(--space-xs);
}

.backup-line .spacer {
  flex: 1;
}

.folder {
  overflow-wrap: anywhere;
}

.warn {
  color: var(--warn);
  overflow-wrap: anywhere;
}

pre {
  margin: var(--space-sm) 0;
  padding: var(--space-sm) var(--space-sm);
  border-radius: var(--radius-md);
  background: var(--surface-2);
  white-space: pre-wrap;
  word-break: break-all;
}
</style>
