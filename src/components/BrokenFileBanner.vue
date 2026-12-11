<script setup lang="ts">
import { ref, watch } from "vue";
import { TriangleAlert, X } from "lucide-vue-next";
import { errorMessage, listBackups, restoreBackup, state, utcTime } from "../store";
import type { Backup } from "../types";

/** fill.json or reference.json isn't valid JSON: the error, and a way back to the newest backup. */
const props = defineProps<{ kind: Backup["kind"]; message: string }>();

const newest = ref<Backup | null>(null);
const busy = ref(false);
const error = ref<string | null>(null);

watch(
  () => props.kind,
  async (kind) => {
    newest.value = null;
    try {
      newest.value = (await listBackups()).find((backup) => backup.kind === kind) ?? null;
    } catch (failed) {
      error.value = errorMessage(failed);
    }
  },
  { immediate: true },
);

const holds = (backup: Backup) =>
  backup.kind === "fill"
    ? `${backup.customers.toLocaleString()} ${backup.customers === 1 ? "customer" : "customers"}, ` +
      `${backup.decisions.toLocaleString()} decisions and assessments`
    : `${backup.customers.toLocaleString()} ${backup.customers === 1 ? "source" : "sources"}, ` +
      `${backup.decisions.toLocaleString()} settled differences`;

async function restore() {
  if (!newest.value) return;
  busy.value = true;
  error.value = await restoreBackup(newest.value);
  busy.value = false;
}
</script>

<template>
  <div class="broken" role="alert">
    <TriangleAlert :size="14" class="bad" />
    <div class="text">
      <div class="strong">
        {{ kind === "fill" ? "matchduck can't read your decisions." : "matchduck can't read the reference." }}
        <template v-if="newest">
          Restore the newest backup, from {{ utcTime(newest.savedAt) }} ({{ holds(newest) }}), to go on.
        </template>
      </div>
      <div class="muted detail">{{ message }}</div>
      <div v-if="error" class="bad detail">{{ error }}</div>
    </div>
    <button v-if="newest" class="pill active" :disabled="busy || state.teamWorking" @click="restore">
      Restore the newest backup
    </button>
    <button class="icon-button" title="Dismiss" @click="state.brokenFile = null"><X :size="13" /></button>
  </div>
</template>

<style scoped>
.broken {
  display: flex;
  align-items: flex-start;
  gap: var(--space-sm);
  margin: var(--space-sm) var(--space-md) 0;
  padding: var(--space-xs) var(--space-sm);
  border: 1px solid var(--bad-border);
  border-radius: var(--radius-md);
  background: var(--bad-band);
}

.broken > svg {
  flex: none;
  margin-top: var(--space-xxs);
}

.text {
  flex: 1;
  min-width: 0;
  overflow-wrap: anywhere;
}

.strong {
  font-weight: 500;
}

.detail {
  font-size: var(--text-caption);
}

.bad {
  color: var(--bad);
}
</style>
