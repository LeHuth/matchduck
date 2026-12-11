<script setup lang="ts">
import { computed, ref } from "vue";

/** A field to type an FFA number and accept it. */
defineProps<{ disabled?: boolean }>();
const emit = defineEmits<{ accept: [ffaNr: number] }>();

const typed = ref("");
const number = computed(() => (/^\d{1,7}$/.test(typed.value.trim()) ? Number(typed.value.trim()) : 0));

function accept() {
  if (!number.value) return;
  emit("accept", number.value);
  typed.value = "";
}
</script>

<template>
  <span class="number-field">
    <input
      v-model="typed"
      class="mono"
      inputmode="numeric"
      placeholder="FFA number"
      spellcheck="false"
      :disabled="disabled"
      @keydown.enter="accept"
    />
    <button class="pill" :disabled="disabled || !number" @click="accept">Accept</button>
  </span>
</template>

<style scoped>
.number-field {
  display: inline-flex;
  align-items: center;
  gap: var(--space-xs);
}

input {
  width: 110px;
  height: var(--control-height);
  padding: 0 var(--space-sm);
  border: 1px solid var(--hairline);
  border-radius: var(--radius-md);
}

input:focus {
  outline: none;
  border-color: var(--hairline-strong);
}
</style>
