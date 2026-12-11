<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue";
import { Check, ChevronDown } from "lucide-vue-next";
import type { SelectGroup, SelectOption } from "../types";

/**
 * A dropdown that looks the same on every platform, in place of the native `<select>`.
 *
 * It follows the WAI-ARIA "select-only combobox" pattern: focus stays on the button, the list is
 * `role="listbox"`, and `aria-activedescendant` names the highlighted option. Keyboard: Enter, Space, or
 * the arrows open it; arrows, Home/End, and PageUp/PageDown move; Enter or Space chooses; Escape and Tab
 * close; typing jumps to the first option that starts with what was typed, open or closed.
 *
 * The list is teleported to <body> and placed with fixed positioning, so a dialog or a scrolling card
 * can't clip it; it opens upwards when there is no room below. Class and style go to the wrapper, so a
 * page sizes it like any element; `label` names the button for screen readers when no <label> does.
 */

const props = withDefaults(
  defineProps<{
    modelValue: string | null;
    options?: SelectOption[];
    groups?: SelectGroup[];
    placeholder?: string;
    disabled?: boolean;
    /** Marks a required choice that is still missing. */
    invalid?: boolean;
    label?: string;
  }>(),
  { options: () => [], groups: () => [], placeholder: "Choose…", disabled: false },
);
const emit = defineEmits<{ "update:modelValue": [value: string]; change: [value: string] }>();

const id = `select-${Math.random().toString(36).slice(2, 10)}`;
const trigger = ref<HTMLButtonElement | null>(null);
const list = ref<HTMLElement | null>(null);
const open = ref(false);
/** Index into `flat` of the highlighted option. */
const active = ref(-1);
const position = ref<Record<string, string>>({});

/** Ungrouped options first, then each group's; `group` is the index into `sections`. */
const sections = computed(() => {
  const all: { label: string | null; options: SelectOption[] }[] = [];
  if (props.options.length) all.push({ label: null, options: props.options });
  for (const group of props.groups) if (group.options.length) all.push(group);
  return all;
});
const flat = computed(() => sections.value.flatMap((section) => section.options));
const indexOf = (option: SelectOption) => flat.value.indexOf(option);
const optionId = (index: number) => `${id}-option-${index}`;

const selected = computed(() => flat.value.find((option) => option.value === props.modelValue) ?? null);
/** The placeholder shows when nothing is chosen, or the chosen value isn't among the options. */
const showsPlaceholder = computed(() => !selected.value);

function choose(index: number) {
  const option = flat.value[index];
  if (!option || option.disabled) return;
  close();
  if (option.value !== props.modelValue) {
    emit("update:modelValue", option.value);
    emit("change", option.value);
  }
}

function enabledFrom(start: number, step: 1 | -1): number {
  const options = flat.value;
  for (let index = start; index >= 0 && index < options.length; index += step) {
    if (!options[index].disabled) return index;
  }
  return -1;
}

function move(to: number, step: 1 | -1) {
  const clamped = Math.max(0, Math.min(flat.value.length - 1, to));
  const next = enabledFrom(clamped, step);
  const found = next === -1 ? enabledFrom(clamped, step === 1 ? -1 : 1) : next;
  if (found !== -1) active.value = found;
}

function place() {
  const button = trigger.value;
  if (!button) return;
  const rect = button.getBoundingClientRect();
  const margin = 8;
  const below = window.innerHeight - rect.bottom - margin;
  const above = rect.top - margin;
  const wanted = Math.min(320, list.value?.scrollHeight ?? 320);
  const up = below < wanted && above > below;
  const room = Math.max(120, (up ? above : below) - 4);
  position.value = {
    left: `${Math.min(rect.left, window.innerWidth - rect.width - margin)}px`,
    minWidth: `${rect.width}px`,
    maxHeight: `${Math.min(320, room)}px`,
    ...(up ? { bottom: `${window.innerHeight - rect.top + 4}px` } : { top: `${rect.bottom + 4}px` }),
  };
}

async function show(at?: number) {
  if (props.disabled || open.value) return;
  open.value = true;
  const current = selected.value ? indexOf(selected.value) : -1;
  active.value = at ?? (current !== -1 ? current : enabledFrom(0, 1));
  place();
  await nextTick();
  place();
  scrollToActive();
}

function close() {
  open.value = false;
}

function toggle() {
  if (open.value) close();
  else void show();
}

function scrollToActive() {
  if (active.value < 0) return;
  list.value?.querySelector(`#${optionId(active.value)}`)?.scrollIntoView({ block: "nearest" });
}
watch(active, () => void nextTick(scrollToActive));

// Type-ahead, as in a native select: letters typed within half a second build one search.
let typed = "";
let typedAt = 0;
function typeAhead(key: string) {
  const now = Date.now();
  typed = now - typedAt > 500 ? key : typed + key;
  typedAt = now;
  const needle = typed.toLowerCase();
  const options = flat.value;
  const from = open.value ? active.value : selected.value ? indexOf(selected.value) : -1;
  // A repeated single letter cycles through the options with that letter.
  const start = typed.length === 1 ? from + 1 : Math.max(from, 0);
  for (let offset = 0; offset < options.length; offset++) {
    const index = (start + offset) % options.length;
    const option = options[index];
    if (!option.disabled && option.label.toLowerCase().startsWith(needle)) {
      if (open.value) active.value = index;
      else choose(index);
      return;
    }
  }
}

function onKeydown(event: KeyboardEvent) {
  if (props.disabled) return;
  const key = event.key;
  if (!open.value) {
    if (["ArrowDown", "ArrowUp", "Enter", " "].includes(key)) {
      event.preventDefault();
      void show(key === "ArrowUp" && !selected.value ? enabledFrom(flat.value.length - 1, -1) : undefined);
    } else if (key.length === 1 && !event.metaKey && !event.ctrlKey && !event.altKey) {
      typeAhead(key);
    }
    return;
  }
  switch (key) {
    case "ArrowDown":
      event.preventDefault();
      if (event.altKey) choose(active.value);
      else move(active.value + 1, 1);
      break;
    case "ArrowUp":
      event.preventDefault();
      if (event.altKey) choose(active.value);
      else move(active.value - 1, -1);
      break;
    case "Home":
      event.preventDefault();
      move(0, 1);
      break;
    case "End":
      event.preventDefault();
      move(flat.value.length - 1, -1);
      break;
    case "PageDown":
      event.preventDefault();
      move(active.value + 10, 1);
      break;
    case "PageUp":
      event.preventDefault();
      move(active.value - 10, -1);
      break;
    case "Enter":
      event.preventDefault();
      choose(active.value);
      break;
    case " ":
      event.preventDefault();
      // Space inside a type-ahead search is part of it, as in "Kino Palast".
      if (Date.now() - typedAt < 500) typeAhead(" ");
      else choose(active.value);
      break;
    case "Escape":
      // Only the list closes, not a dialog around it.
      event.preventDefault();
      event.stopPropagation();
      close();
      break;
    case "Tab":
      close();
      break;
    default:
      if (key.length === 1 && !event.metaKey && !event.ctrlKey && !event.altKey) typeAhead(key);
  }
}

function onPointerDown(event: PointerEvent) {
  const target = event.target as Node;
  if (trigger.value?.contains(target) || list.value?.contains(target)) return;
  close();
}

watch(open, (isOpen) => {
  if (isOpen) {
    document.addEventListener("pointerdown", onPointerDown, true);
    window.addEventListener("resize", place);
    window.addEventListener("scroll", onScroll, true);
    window.addEventListener("blur", close);
  } else {
    removeListeners();
  }
});

/** Scrolling the page moves the button; scrolling inside the list doesn't. */
function onScroll(event: Event) {
  if (list.value && list.value.contains(event.target as Node)) return;
  place();
}

function removeListeners() {
  document.removeEventListener("pointerdown", onPointerDown, true);
  window.removeEventListener("resize", place);
  window.removeEventListener("scroll", onScroll, true);
  window.removeEventListener("blur", close);
}

watch(
  () => props.disabled,
  (disabled) => disabled && close(),
);
onBeforeUnmount(removeListeners);
</script>

<template>
  <div class="select" :class="{ invalid }">
  <button
    ref="trigger"
    type="button"
    role="combobox"
    class="select-trigger"
    :class="{ open, placeholder: showsPlaceholder }"
    :aria-label="label"
    :aria-invalid="invalid || undefined"
    :disabled="disabled"
    aria-haspopup="listbox"
    :aria-expanded="open"
    :aria-controls="`${id}-list`"
    :aria-activedescendant="open && active >= 0 ? optionId(active) : undefined"
    :title="selected?.title ?? selected?.label"
    @click="toggle"
    @keydown="onKeydown"
  >
    <span class="select-value">
      <template v-if="selected">
        {{ selected.label }}<span v-if="selected.hint" class="select-hint">{{ selected.hint }}</span>
      </template>
      <template v-else>{{ modelValue || placeholder }}</template>
    </span>
    <ChevronDown :size="14" class="select-chevron" aria-hidden="true" />
  </button>

  <Teleport to="body">
    <div v-if="open" :id="`${id}-list`" ref="list" class="select-list" role="listbox" :style="position" @mousedown.prevent>
      <div
        v-for="(section, sectionIndex) in sections"
        :key="sectionIndex"
        :role="section.label !== null ? 'group' : undefined"
        :aria-labelledby="section.label !== null ? `${id}-group-${sectionIndex}` : undefined"
        class="select-section"
      >
        <div v-if="section.label !== null" :id="`${id}-group-${sectionIndex}`" class="select-group" role="presentation">
          {{ section.label }}
        </div>
        <div
          v-for="option in section.options"
          :id="optionId(indexOf(option))"
          :key="option.value"
          role="option"
          class="select-option"
          :class="{ active: indexOf(option) === active, chosen: option.value === modelValue }"
          :aria-selected="option.value === modelValue"
          :aria-disabled="option.disabled || undefined"
          :title="option.title"
          @pointermove="!option.disabled && (active = indexOf(option))"
          @click="choose(indexOf(option))"
        >
          <span class="select-option-label">
            {{ option.label }}<span v-if="option.hint" class="select-hint">{{ option.hint }}</span>
          </span>
          <Check v-if="option.value === modelValue" :size="14" class="select-check" aria-hidden="true" />
        </div>
      </div>
      <div v-if="!flat.length" class="select-empty">Nothing to choose from</div>
    </div>
  </Teleport>
  </div>
</template>
