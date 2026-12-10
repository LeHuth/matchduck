<script setup lang="ts">
import { computed, ref } from "vue";
import { FileUp } from "lucide-vue-next";
import { isTauri } from "../api";
import { startImport, setHideFfaNumbers, setShareDatabase, state } from "../store";
import { pickDataFiles } from "../pickFiles";
import KnowledgeCard from "../components/KnowledgeCard.vue";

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
      <p class="muted">
        Run this once in a terminal to connect Claude Code. In a sandbox that forgets its setup, run it again in every
        new session:
      </p>
      <pre class="mono">{{ mcpCommand }}</pre>
      <button class="pill" @click="copyMcpCommand">{{ copied ? "Copied" : "Copy" }}</button>
      <label v-if="state.status" class="option hide-numbers">
        <input
          type="checkbox"
          :checked="state.status.hideFfaNumbers"
          @change="setHideFfaNumbers(($event.target as HTMLInputElement).checked)"
        />
        <span>
          Hide FFA numbers from Claude
          <span class="muted option-detail">
            <template v-if="state.status.hideFfaNumbers">
              Claude gets a token such as R-3fa94c21b0 in place of each FFA number, in every tool and in its queries,
              which read a copy of the database without the numbers. You still see the numbers here, also in Claude's
              notes. Numbers in free text of your own tables, such as a note column, aren't replaced. Start a new
              Claude session after you change this.
            </template>
            <template v-else>
              Claude reads the FFA numbers as they are, and they are sent to Anthropic with the rest of what it reads.
            </template>
          </span>
        </span>
      </label>
    </section>

    <KnowledgeCard v-if="state.status" />

    <p v-if="state.status" class="hint">DuckDB {{ state.status.duckdbVersion }}</p>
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

.hide-numbers {
  margin-top: var(--space-sm);
}

.option-detail {
  display: block;
  font-size: var(--text-caption);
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
