<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from "vue";
import type { MenuItem } from "../types";

/**
 * A button that opens a menu of actions, after the WAI-ARIA menu button pattern; focus stays on the
 * button, as in SelectMenu. The default slot is the button's content. `iconOnly` makes it an icon
 * button, which `label` then names.
 */
const props = defineProps<{ items: MenuItem[]; label: string; iconOnly?: boolean }>();

const id = `menu-${Math.random().toString(36).slice(2, 10)}`;
const root = ref<HTMLElement | null>(null);
const open = ref(false);
/** Index of the highlighted item; -1 for none. */
const active = ref(-1);

/** The first enabled item from `start` in direction `step`, wrapping around; -1 when none is enabled. */
function enabledFrom(start: number, step: 1 | -1): number {
  const count = props.items.length;
  for (let offset = 0; offset < count; offset++) {
    const index = (((start + offset * step) % count) + count) % count;
    if (!props.items[index].disabled) return index;
  }
  return -1;
}

function close() {
  open.value = false;
}

function toggle() {
  active.value = -1;
  open.value = !open.value;
}

function choose(index: number) {
  const item = props.items[index];
  if (!item || item.disabled) return;
  close();
  item.action();
}

function onKeydown(event: KeyboardEvent) {
  const last = props.items.length - 1;
  if (!open.value) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      active.value = event.key === "ArrowDown" ? enabledFrom(0, 1) : enabledFrom(last, -1);
      open.value = true;
    }
    return;
  }
  switch (event.key) {
    case "ArrowDown":
      event.preventDefault();
      active.value = enabledFrom(active.value + 1, 1);
      break;
    case "ArrowUp":
      event.preventDefault();
      active.value = enabledFrom(active.value === -1 ? last : active.value - 1, -1);
      break;
    case "Home":
      event.preventDefault();
      active.value = enabledFrom(0, 1);
      break;
    case "End":
      event.preventDefault();
      active.value = enabledFrom(last, -1);
      break;
    case "Enter":
    case " ":
      if (active.value === -1) return;
      event.preventDefault();
      choose(active.value);
      break;
    case "Escape":
      event.preventDefault();
      event.stopPropagation();
      close();
      break;
    case "Tab":
      close();
      break;
  }
}

function onPointerDown(event: PointerEvent) {
  if (!root.value?.contains(event.target as Node)) close();
}

function removeListeners() {
  document.removeEventListener("pointerdown", onPointerDown, true);
  window.removeEventListener("blur", close);
}

watch(open, (isOpen) => {
  if (isOpen) {
    document.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("blur", close);
  } else {
    removeListeners();
  }
});
onBeforeUnmount(removeListeners);
</script>

<template>
  <div ref="root" class="action-menu">
    <button
      type="button"
      :class="iconOnly ? 'icon-button' : 'pill'"
      :aria-label="iconOnly ? label : undefined"
      :title="iconOnly ? label : undefined"
      aria-haspopup="menu"
      :aria-expanded="open"
      :aria-controls="`${id}-list`"
      :aria-activedescendant="open && active >= 0 ? `${id}-item-${active}` : undefined"
      @click="toggle"
      @keydown="onKeydown"
    >
      <slot />
    </button>
    <div v-if="open" :id="`${id}-list`" class="select-list menu-list" role="menu" :aria-label="label" @mousedown.prevent>
      <template v-for="(item, index) in items" :key="item.label">
        <div v-if="item.separated" class="menu-separator" role="separator" />
        <div
          :id="`${id}-item-${index}`"
          role="menuitem"
          class="select-option"
          :class="{ active: index === active, danger: item.danger && !item.disabled }"
          :aria-disabled="item.disabled || undefined"
          :title="item.title"
          @pointermove="!item.disabled && (active = index)"
          @click="choose(index)"
        >
          <component :is="item.icon" v-if="item.icon" :size="14" class="menu-icon" aria-hidden="true" />
          <span class="select-option-label">{{ item.label }}</span>
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.action-menu {
  position: relative;
  display: inline-flex;
}

/* The page places the list, unlike SelectMenu's: under the button, right edges in line. */
.menu-list {
  position: absolute;
  top: calc(100% + var(--space-xxs));
  right: 0;
  min-width: 200px;
  white-space: nowrap;
}

.menu-icon {
  flex: none;
  color: var(--ink-subtle);
}

.menu-separator {
  height: 1px;
  margin: var(--space-xxs) 0;
  background: var(--hairline);
}

.danger,
.danger .menu-icon {
  color: var(--bad);
}
</style>
