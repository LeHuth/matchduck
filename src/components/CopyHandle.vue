<script setup lang="ts">
import { ref } from "vue";
import { Check, Copy } from "lucide-vue-next";

/**
 * An item's handle, for telling the assistant which item to look at: shows the short form and copies the
 * whole line, such as "matchduck review item Alpenrepublik 844".
 */
const props = defineProps<{ label: string; text: string }>();

const COPIED_SHOWN_MS = 1500;
const copied = ref(false);
const failed = ref(false);

async function copy() {
  try {
    await navigator.clipboard.writeText(props.text);
    failed.value = false;
    copied.value = true;
    setTimeout(() => (copied.value = false), COPIED_SHOWN_MS);
  } catch {
    // The webview refuses the clipboard without focus or permission; the title then shows the text to copy by hand.
    failed.value = true;
  }
}
</script>

<template>
  <button
    class="handle"
    :class="{ failed }"
    :title="failed ? `Couldn't copy. Select and copy: ${text}` : `Copy “${text}” to give to Claude`"
    @click="copy"
  >
    <span class="mono">{{ label }}</span>
    <Check v-if="copied" :size="12" />
    <Copy v-else :size="12" />
  </button>
</template>

<style scoped>
.handle {
  display: inline-flex;
  align-items: center;
  gap: var(--space-xxs);
  padding: 2px 8px;
  border: 1px solid var(--hairline);
  border-radius: var(--radius-xs);
  background: var(--surface-2);
  color: var(--ink-subtle);
  font-size: var(--text-caption);
  user-select: text;
}

.handle:hover {
  border-color: var(--hairline-strong);
  color: var(--ink);
}

.handle.failed {
  border-color: var(--bad-border);
  color: var(--bad);
}

.mono {
  overflow-wrap: anywhere;
}
</style>
