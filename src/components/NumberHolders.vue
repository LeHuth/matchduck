<script setup lang="ts">
import { reactive } from "vue";
import { ChevronRight } from "lucide-vue-next";
import FillSourceRows from "./FillSourceRows.vue";
import type { DetailCinema } from "../types";

/** The reference rows that have one number; each opens to its rows in every table of its source. */
const props = defineProps<{
  holders: DetailCinema[];
  /** The cinemas whose rows the dialog already shows: they start closed, the others open. */
  shownElsewhere: { source: string; id: string }[];
}>();

const cinemaKey = (cinema: { source: string; id: string }) => `${cinema.source.toLowerCase()}|${cinema.id}`;

/** The keys the person toggled away from their start. */
const toggled = reactive(new Set<string>());

const isOpen = (holder: DetailCinema) => {
  const key = cinemaKey(holder);
  const startsOpen = !props.shownElsewhere.some((cinema) => cinemaKey(cinema) === key);
  return startsOpen !== toggled.has(key);
};
function toggle(holder: DetailCinema) {
  const key = cinemaKey(holder);
  if (!toggled.delete(key)) toggled.add(key);
}
const address = (place: DetailCinema) =>
  [place.street, [place.postalCode, place.city].filter(Boolean).join(" ")].filter(Boolean).join(", ");
</script>

<template>
  <div class="scroll">
    <table class="list">
      <thead>
        <tr><th>Source</th><th>Name</th><th>Address</th><th /></tr>
      </thead>
      <tbody>
        <template v-for="holder in holders" :key="cinemaKey(holder)">
          <tr>
            <td>{{ holder.source }} <span class="mono muted">{{ holder.id }}</span></td>
            <td>{{ holder.name }}</td>
            <td>{{ address(holder) }}</td>
            <td class="toggle">
              <button class="disclose" :aria-expanded="isOpen(holder)" @click="toggle(holder)">
                <ChevronRight :size="13" class="chevron" :class="{ open: isOpen(holder) }" /> Rows
              </button>
            </td>
          </tr>
          <tr v-if="isOpen(holder)" class="rows">
            <td colspan="4">
              <p v-if="!holder.rows.length" class="muted">The source's tables have no row with this ID any more.</p>
              <FillSourceRows v-for="(rows, index) in holder.rows" :key="index" :rows="rows" />
            </td>
          </tr>
        </template>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.scroll {
  overflow-x: auto;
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
  vertical-align: top;
  overflow-wrap: anywhere;
}

.list th {
  color: var(--ink-subtle);
  font-size: var(--text-caption);
  font-weight: 500;
}

.list tbody tr:last-child td {
  border-bottom: 0;
}

.list .toggle {
  width: 1%;
  white-space: nowrap;
}

.list tr.rows td {
  padding: var(--space-xs) var(--space-xs) var(--space-sm) var(--space-md);
  border-left: 2px solid var(--hairline);
}

p {
  margin: 0 0 var(--space-xs);
}

.disclose {
  display: inline-flex;
  align-items: center;
  gap: var(--space-xxs);
  padding: var(--space-xxs) var(--space-xs);
  border: 0;
  border-radius: var(--radius-md);
  background: transparent;
  color: var(--ink-subtle);
  font-size: var(--text-caption);
}

.disclose:hover {
  background: var(--surface-3);
  color: var(--ink);
}

.chevron {
  transition: transform 0.12s ease;
}

.chevron.open {
  transform: rotate(90deg);
}
</style>
