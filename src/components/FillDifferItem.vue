<script setup lang="ts">
import type { FillRow } from "../types";
defineProps<{ row: FillRow; customer: string }>();
</script>

<template>
  <li class="item-card">
    <strong>{{ row.name }}</strong> · {{ row.street }} · {{ row.city }}
    <span class="mono muted">{{ customer }} · ID {{ row.theaterId }}</span>
    <p v-if="!row.candidates.length" class="muted">No reference candidate</p>
    <p v-for="candidate in row.candidates" :key="candidate.source + ':' + candidate.id + ':' + candidate.ffaNr">
      {{ candidate.source }} · {{ candidate.name }} · {{ candidate.street }} · {{ candidate.city }}
      <strong>FFA {{ candidate.ffaNr }}</strong>
    </p>
  </li>
</template>
