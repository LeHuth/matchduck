<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, ref } from "vue";
import { isTauri } from "../api";
import {
  chooseReference, connectTeam, currentConflict, disconnectTeam, discardBlocked, peerEvidence, suggestions, team,
} from "../team";

const props = defineProps<{ customer: string | null }>();
const name = ref(team.name);
const address = ref(team.address);
const pairing = ref("");
const servers = ref<string[]>([]);
const error = ref("");
const finding = ref(false);
const conflicts = computed(() => {
  const groups = new Map<string, typeof team.references>();
  for (const row of team.references) {
    if (!groups.has(row.uuid)) groups.set(row.uuid, []);
    groups.get(row.uuid)!.push(row);
  }
  return [...groups.values()];
});
async function choose(row: typeof team.references[number]) {
  error.value = "";
  try { await chooseReference(row); }
  catch (e) { error.value = String(e); }
}
const hints = computed(() => suggestions(props.customer));
const evidence = computed(() => peerEvidence(props.customer));
const conflict = computed(currentConflict);
async function discover() {
  error.value = "";
  finding.value = true;
  try {
    servers.value = await invoke<string[]>("team_discover");
    if (servers.value.length === 1) address.value = servers.value[0];
    if (!servers.value.length) error.value = "No server found. Enter its address manually.";
  } catch (e) { error.value = String(e); }
  finally { finding.value = false; }
}
async function connect() {
  error.value = "";
  try {
    await connectTeam(name.value, address.value, pairing.value);
    pairing.value = "";
  } catch (e) { error.value = String(e); }
}
async function disconnect() {
  try { await disconnectTeam(); }
  catch (e) { error.value = String(e); }
}
</script>

<template>
  <details v-if="isTauri" class="card collaboration">
    <summary>
      Team sync
      <span class="muted" aria-live="polite">
        {{ !team.active ? "Off" : team.connected ? team.online + " online" : "Offline · retrying" }}
        <template v-if="team.active && team.pending.length"> · {{ team.pending.length }} pending</template>
        <template v-if="team.active && team.blocked"> · Review required</template>
        <template v-if="conflicts.length"> · {{ conflicts.length }} reference conflicts</template>
        <template v-if="team.referenceHints.length"> · {{ team.referenceHints.length }} reference suggestions</template>
        <template v-if="hints.length"> · {{ hints.length }} team suggestions</template>
        <template v-if="evidence.length"> · {{ evidence.length }} accepted elsewhere</template>
      </span>
    </summary>
    <template v-if="!team.active">
      <p>Share your new Fill decisions with the paired team across customers. Other reviewers’ choices appear as suggestions.</p>
      <form @submit.prevent="connect">
        <label>Your name<input v-model.trim="name" required maxlength="60" /></label>
        <label>Server<input v-model.trim="address" required placeholder="Host and port" list="team-servers" /></label>
        <datalist id="team-servers"><option v-for="server in servers" :key="server">{{ server }}</option></datalist>
        <button type="button" class="pill" :disabled="finding || team.busy" @click="discover">{{ finding ? "Searching…" : "Find servers" }}</button>
        <label>Team password<input v-model="pairing" required type="password" autocomplete="current-password" /></label>
        <button class="pill active" :disabled="team.busy || finding">Connect</button>
      </form>
      <p class="muted">Use the password from your team lead. Existing pairing codes also work on servers still using them.</p>
    </template>
    <template v-else>
      <p>{{ team.name }} · {{ team.address }} · {{ customer || "No customer selected" }}
        <button class="pill" :disabled="team.busy" @click="disconnect">Disconnect</button>
      </p>
      <p v-if="team.error || team.storageError" role="alert">{{ team.error }} {{ team.storageError }}</p>
      <div v-if="team.blocked && team.pending[0]" role="alert">
        <p>{{ team.blocked }} Sync paused for {{ team.pending[0].customer }} theater {{ team.pending[0].theaterId }}.</p>
        <p>Your change · {{ team.pending[0].action }} {{ team.pending[0].ffa }}</p>
        <p v-if="conflict">Team · {{ conflict.actor }} · {{ conflict.action }} {{ conflict.ffa }}</p>
        <p>Discarding queued changes leaves your local Fill untouched. Review the theater before deciding again.</p>
        <button class="pill" :disabled="team.busy" @click="discardBlocked">Discard pending changes for this theater</button>
      </div>
      <section v-if="conflicts.length">
        <h3>Reference conflicts</h3>
        <p>Choose the reference for the whole team. This changes shared suggestions and leaves customer files untouched. Leave uncertain cases open.</p>
        <details v-for="group in conflicts" :key="group[0].uuid">
          <summary>#{{ group[0].theater }} · {{ group[0].name }}</summary>
          <p v-for="(row, index) in group" :key="index">
            {{ row.source }} · {{ row.name }} · {{ row.address }}
            <button class="pill" :disabled="team.busy || !team.connected" @click="choose(row)">Use FFA {{ row.ffa }} for team</button>
          </p>
        </details>
      </section>
      <details v-if="team.referenceHints.length">
        <summary>Reference suggestions for {{ customer }}</summary>
        <p v-for="hint in team.referenceHints" :key="hint.theater">
          #{{ hint.theater }} · {{ hint.name }} · FFA {{ hint.ffa }}
        </p>
      </details>
      <p v-if="hints.length">Check these suggestions in Fill before accepting them.</p>
      <ul v-if="hints.length">
        <li v-for="hint in hints" :key="hint.event.id + ':' + hint.target">
          #{{ hint.target }} · {{ hint.event.name }} · FFA {{ hint.event.ffa }} · {{ hint.event.actor }} ({{ hint.event.customer }})
        </li>
      </ul>
      <details v-if="evidence.length">
        <summary>Accepted elsewhere, no approved shared number</summary>
        <p>The reference is disputed or the cinemas aren’t linked yet. Check that it is the same cinema.</p>
        <ul>
          <li v-for="item in evidence" :key="item.event.id + ':' + item.target">
            #{{ item.target }} · {{ item.event.name }} · FFA {{ item.evidence.ffa }} · {{ item.event.actor }} ({{ item.event.customer }})
          </li>
        </ul>
      </details>
    </template>
    <p v-if="error" role="alert">{{ error }}</p>
  </details>
</template>

<style scoped>
.collaboration { display: block; }
summary { cursor: pointer; font-weight: 600; }
summary span { margin-left: 8px; }
form { display: flex; align-items: end; gap: 8px; flex-wrap: wrap; }
label { display: grid; gap: 4px; }
ul { max-height: 180px; overflow: auto; }
[role="alert"] { color: #a13a25; }
</style>
