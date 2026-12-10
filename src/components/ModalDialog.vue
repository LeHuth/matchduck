<script setup lang="ts">
import { onBeforeUnmount } from "vue";
import { X } from "lucide-vue-next";

/** `wide` is for dialogs that are read rather than filled in; `docked` shows one beside the page instead of over it. */
defineProps<{ title: string; wide?: boolean; docked?: boolean }>();
const emit = defineEmits<{ close: [] }>();

function closeOnEscape(event: KeyboardEvent) {
  if (event.key === "Escape") emit("close");
}

document.addEventListener("keydown", closeOnEscape);
onBeforeUnmount(() => document.removeEventListener("keydown", closeOnEscape));
</script>

<template>
  <div class="backdrop" :class="{ docked }" @mousedown.self="emit('close')">
    <div class="dialog card" :class="{ wide }" role="dialog" :aria-label="title">
      <div class="card-header">
        <span class="card-title">{{ title }}</span>
        <span class="spacer" />
        <button class="icon-button" title="Close" @click="emit('close')"><X :size="13" /></button>
      </div>
      <slot />
      <div class="footer">
        <slot name="footer" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.backdrop {
  position: absolute;
  inset: 0;
  z-index: 5;
  display: grid;
  place-items: center;
  padding: var(--space-lg);
  background: var(--overlay);
}

.dialog {
  width: min(560px, 100%);
  max-height: 100%;
  overflow: auto;
  box-shadow: 0 12px 32px rgb(8 9 10 / 12%);
}

.dialog.wide {
  width: min(880px, 100%);
}

.backdrop.docked {
  position: sticky;
  inset: 0 auto auto;
  z-index: auto;
  display: block;
  padding: 0;
  background: none;
}

.docked .dialog {
  width: 100%;
  max-height: calc(100vh - 110px);
  box-shadow: none;
}

.footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-xs);
  margin-top: var(--space-md);
}
</style>
