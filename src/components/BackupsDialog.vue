<script setup lang="ts">
import { onMounted, ref } from "vue";
import ModalDialog from "./ModalDialog.vue";
import { errorMessage, listBackups, restoreBackup, state, utcTime } from "../store";
import type { Backup } from "../types";

/** The backups of the decisions and the reference, newest first, each with Restore. */
const emit = defineEmits<{ close: [] }>();

const backups = ref<Backup[] | null>(null);
const confirming = ref<Backup | null>(null);
const busy = ref(false);
const error = ref<string | null>(null);

const what = (backup: Backup) => (backup.kind === "fill" ? "Decisions" : "Reference");
const holds = (backup: Backup) =>
  backup.kind === "fill"
    ? `${backup.customers.toLocaleString()} ${backup.customers === 1 ? "customer" : "customers"}, ` +
      `${backup.decisions.toLocaleString()} decisions and assessments`
    : `${backup.customers.toLocaleString()} ${backup.customers === 1 ? "source" : "sources"}, ` +
      `${backup.decisions.toLocaleString()} settled differences`;

async function load() {
  try {
    backups.value = await listBackups();
  } catch (failed) {
    error.value = errorMessage(failed);
  }
}

async function restore() {
  const backup = confirming.value;
  if (!backup) return;
  busy.value = true;
  error.value = await restoreBackup(backup);
  busy.value = false;
  confirming.value = null;
  await load();
}

onMounted(load);
</script>

<template>
  <ModalDialog title="Backups" wide @close="emit('close')">
    <p class="muted intro">
      matchduck backs up your decisions and the reference every 10 minutes of work. It keeps the newest 50 backups and
      one for each older day. A restore keeps the file it replaces.
    </p>

    <p v-if="!backups && !error" class="muted">Loading…</p>
    <p v-else-if="backups && !backups.length" class="muted">
      No backups yet. The first is made when you change a decision or the reference.
    </p>
    <div v-else-if="backups" class="scroll">
      <table class="list">
        <thead>
          <tr>
            <th>What</th>
            <th>Saved</th>
            <th>Holds</th>
            <th />
          </tr>
        </thead>
        <tbody>
          <tr v-for="backup in backups" :key="backup.name" :class="{ current: confirming?.name === backup.name }">
            <td class="strong">{{ what(backup) }}</td>
            <td>{{ utcTime(backup.savedAt) }}</td>
            <td class="muted">{{ holds(backup) }}</td>
            <td class="action">
              <button class="pill" :disabled="busy || state.teamWorking" @click="confirming = backup">Restore</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <div v-if="confirming" class="confirm">
      <span>
        Put back the {{ confirming.kind === "fill" ? "decisions" : "reference" }} of
        <strong>{{ utcTime(confirming.savedAt) }}</strong>, with {{ holds(confirming) }}? What you have now is replaced;
        matchduck keeps it in a file next to it.
      </span>
      <button class="pill active" :disabled="busy" @click="restore">Restore</button>
      <button class="pill" :disabled="busy" @click="confirming = null">Cancel</button>
    </div>
    <p v-if="error" class="error">{{ error }}</p>

    <template #footer>
      <button class="pill" @click="emit('close')">Close</button>
    </template>
  </ModalDialog>
</template>

<style scoped>
p {
  margin: 0;
}

.intro {
  margin-bottom: var(--space-sm);
}

.scroll {
  max-height: 360px;
  overflow: auto;
}

.list {
  width: 100%;
  border-collapse: collapse;
}

.list th,
.list td {
  padding: var(--space-xxs) var(--space-xs);
  border-bottom: 1px solid var(--hairline);
  text-align: left;
  vertical-align: middle;
}

.list th {
  color: var(--ink-subtle);
  font-size: var(--text-caption);
  font-weight: 500;
}

.list tbody tr:last-child td {
  border-bottom: 0;
}

tr.current td {
  background: var(--surface-2);
}

.strong {
  font-weight: 500;
}

.action {
  width: 1%;
  text-align: right;
}

.confirm {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--space-xs);
  margin-top: var(--space-sm);
  padding: var(--space-xs) var(--space-sm);
  border-radius: var(--radius-md);
  background: var(--warn-band);
}

.confirm span {
  flex: 1;
  min-width: 240px;
}

.error {
  margin-top: var(--space-sm);
  color: var(--bad);
  font-size: var(--text-caption);
  overflow-wrap: anywhere;
}
</style>
