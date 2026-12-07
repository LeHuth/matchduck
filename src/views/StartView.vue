<script setup lang="ts">
import { computed, ref } from "vue";
import { FileUp } from "lucide-vue-next";
import { isTauri } from "../api";
import { startImport, setShareDatabase, state } from "../store";
import { pickDataFiles } from "../pickFiles";

const copied = ref(false);

const mcpCommand = computed(() => {
  const status = state.status;
  if (!status?.mcpUrl || !status.mcpToken) return null;
  return `claude mcp add --transport http matchduck ${status.mcpUrl} --header "Authorization: Bearer ${status.mcpToken}"`;
});

async function pickAndImport() {
  await startImport(await pickDataFiles());
}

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
    </section>

    <section v-if="mcpCommand" class="card">
      <div class="card-header">
        <span class="card-title">Claude Code</span>
      </div>
      <p class="muted">Run this once in a terminal to give Claude Code the <code>query</code> tool:</p>
      <pre class="mono">{{ mcpCommand }}</pre>
      <button class="pill" @click="copyMcpCommand">{{ copied ? "Copied" : "Copy" }}</button>
    </section>

    <p v-if="state.status" class="hint">DuckDB {{ state.status.duckdbVersion }}</p>
  </div>
</template>

<style scoped>
.start {
  display: grid;
  align-content: start;
  gap: 16px;
  max-width: 760px;
  margin: 0 auto;
  padding: 36px 10px;
}

.intro {
  display: grid;
  gap: 8px;
}

h1 {
  margin: 0;
  font-size: 20px;
  font-weight: 500;
}

p {
  margin: 0;
}

.hint {
  color: var(--text-3);
  font-size: 12px;
}

.path {
  margin-bottom: 10px;
  color: var(--text-2);
  overflow-wrap: anywhere;
}

.option {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  cursor: pointer;
}

.option input {
  margin: 3px 0 0;
}

.option-detail {
  display: block;
  font-size: 12px;
}

pre {
  margin: 10px 0;
  padding: 10px 12px;
  border-radius: var(--radius);
  background: var(--band);
  white-space: pre-wrap;
  word-break: break-all;
}
</style>
