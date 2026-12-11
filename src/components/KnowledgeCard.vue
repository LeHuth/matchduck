<script setup lang="ts">
import { onMounted, ref, watch } from "vue";
import { Plus, Trash2 } from "lucide-vue-next";
import { api } from "../api";
import { errorMessage, state } from "../store";
import type { KnowledgeEntry } from "../types";

/**
 * The notes Claude reads at the start of every session, since it keeps no memory of its own: what it and the users
 * learned about the data. Claude adds notes itself; a person adds rules and removes what is wrong.
 */
const entries = ref<KnowledgeEntry[]>([]);
const topic = ref("");
const text = ref("");
const adding = ref(false);
const busy = ref(false);
const error = ref<string | null>(null);

async function run(work: () => Promise<KnowledgeEntry[]>): Promise<boolean> {
  busy.value = true;
  error.value = null;
  try {
    entries.value = await work();
    return true;
  } catch (failure) {
    error.value = errorMessage(failure);
    return false;
  } finally {
    busy.value = false;
  }
}

async function add() {
  if (await run(() => api.addKnowledge(topic.value, text.value))) {
    topic.value = "";
    text.value = "";
    adding.value = false;
  }
}

const reload = () => run(() => api.knowledge());
onMounted(reload);
// A note Claude adds over MCP shows without a Reload.
watch(() => state.assistantChanges, reload);
</script>

<template>
  <section class="card">
    <div class="card-header">
      <span class="card-title">What Claude knows</span>
      <span class="muted">{{ entries.length.toLocaleString() }}</span>
      <span class="spacer" />
      <button class="pill" :disabled="busy" @click="reload">Reload</button>
      <button v-if="!adding" class="pill active" @click="adding = true"><Plus :size="13" /> Add note</button>
    </div>
    <p class="muted">
      Claude starts every session without memory and reads these notes first, together with the rules and the state of
      the work. It adds what it learns; add your own rules here, and remove notes that are wrong.
    </p>

    <form v-if="adding" class="add" @submit.prevent="add">
      <input v-model="topic" placeholder="Topic, such as SHARC or a customer" maxlength="60" spellcheck="false" />
      <textarea v-model="text" placeholder="What should Claude know? Give an example ID or number." maxlength="1000" rows="3" />
      <div class="add-actions">
        <button class="pill active" type="submit" :disabled="busy || !topic.trim() || !text.trim()">Save</button>
        <button class="pill" type="button" @click="adding = false">Cancel</button>
      </div>
    </form>
    <p v-if="error" class="error">{{ error }}</p>

    <ul v-if="entries.length" class="notes">
      <li v-for="entry in entries" :key="entry.id">
        <div class="note-head">
          <span class="strong">{{ entry.topic }}</span>
          <span class="tag" :class="{ open: entry.by === 'assistant' }">{{ entry.by }}</span>
          <span class="muted when">{{ entry.at }} UTC</span>
          <span class="spacer" />
          <button class="icon-button" title="Remove the note" :disabled="busy" @click="run(() => api.removeKnowledge(entry.id))">
            <Trash2 :size="13" />
          </button>
        </div>
        <p>{{ entry.text }}</p>
      </li>
    </ul>
  </section>
</template>

<style scoped>
p {
  margin: 0;
  overflow-wrap: anywhere;
}

.add {
  display: grid;
  gap: var(--space-xs);
  margin-top: var(--space-sm);
}

.add input,
.add textarea {
  padding: var(--space-xs) var(--space-sm);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-md);
  font: inherit;
  resize: vertical;
}

.add input:focus,
.add textarea:focus {
  outline: none;
  border-color: var(--hairline-strong);
}

.add-actions {
  display: flex;
  gap: var(--space-xs);
}

.notes {
  display: grid;
  margin: var(--space-sm) 0 0;
  padding: 0;
  list-style: none;
}

.notes li {
  padding: var(--space-xs) 0;
  border-top: 1px solid var(--hairline);
}

.note-head {
  display: flex;
  align-items: center;
  gap: var(--space-xs);
}

.spacer {
  flex: 1;
}

.strong {
  font-weight: 500;
}

.when {
  font-size: var(--text-caption);
}

.error {
  margin-top: var(--space-xs);
  color: var(--bad);
  font-size: var(--text-caption);
}
</style>
