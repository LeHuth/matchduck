<script setup lang="ts">
import { computed, ref } from "vue";
import { Info } from "lucide-vue-next";

/**
 * An (i) button with a panel of details that shows while the pointer is over either of them or the
 * focus is in them; a click keeps it open until a click elsewhere or Escape. The slot gets `close`.
 */
defineProps<{ label: string }>();

const id = `info-${Math.random().toString(36).slice(2, 10)}`;
const root = ref<HTMLElement | null>(null);
const trigger = ref<HTMLButtonElement | null>(null);
const hovered = ref(false);
const focused = ref(false);
const open = computed(() => hovered.value || focused.value);

function onFocusOut(event: FocusEvent) {
  if (!root.value?.contains(event.relatedTarget as Node | null)) focused.value = false;
}

function close() {
  hovered.value = false;
  if (root.value?.contains(document.activeElement)) (document.activeElement as HTMLElement).blur();
}
</script>

<template>
  <span
    ref="root"
    class="info"
    @mouseenter="hovered = true"
    @mouseleave="hovered = false"
    @focusin="focused = true"
    @focusout="onFocusOut"
    @keydown.escape.stop="close"
  >
    <!-- Not every browser focuses a button on click, and the focus is what keeps the panel open. -->
    <button
      ref="trigger"
      type="button"
      class="icon-button"
      :aria-label="label"
      :aria-expanded="open"
      :aria-controls="`${id}-panel`"
      @click="trigger?.focus()"
    >
      <Info :size="13" />
    </button>
    <span v-if="open" class="anchor">
      <span :id="`${id}-panel`" class="panel" role="group" :aria-label="label">
        <slot :close="close" />
      </span>
    </span>
  </span>
</template>

<style scoped>
.info {
  position: relative;
  display: inline-flex;
}

/* The padding bridges the gap to the button, so the pointer can cross it without closing the panel. */
.anchor {
  position: absolute;
  top: 100%;
  left: 0;
  z-index: 50;
  padding-top: var(--space-xxs);
}

.panel {
  display: block;
  width: max-content;
  max-width: min(560px, calc(100vw - var(--space-xl)));
  padding: var(--space-sm);
  border: 1px solid var(--hairline-strong);
  border-radius: var(--radius-lg);
  background: var(--surface-1);
  box-shadow: 0 8px 24px rgb(8 9 10 / 10%);
  font-weight: 400;
}
</style>
