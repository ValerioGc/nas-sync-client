<script setup lang="ts" generic="T extends string">

import { useId, useTemplateRef } from 'vue';

interface Props {
  label: string;
  tabs: readonly { id: T; label: string }[];
}

const props = defineProps<Props>();

const selected = defineModel<T>({ required: true });

const id = useId();
const buttons = useTemplateRef<HTMLButtonElement[]>('buttons');

const STEPS: Record<string, (index: number, last: number) => number> = {
  ArrowRight: (index, last) => (index === last ? 0 : index + 1),
  ArrowLeft: (index, last) => (index === 0 ? last : index - 1),
  Home: () => 0,
  End: (_index, last) => last,
};

function move(event: KeyboardEvent, index: number) {
  const next = STEPS[event.key]?.(index, props.tabs.length - 1);
  const tab = next === undefined ? undefined : props.tabs[next];
  if (next !== undefined && tab) {
    event.preventDefault();
    selected.value = tab.id;
    buttons.value?.[next]?.focus();
  }
}

</script>

<template>
  <div class="common_tabs" role="tablist" :aria-label="label">
    <button
      v-for="(tab, index) in tabs"
      :id="`${id}_${tab.id}`"
      :key="tab.id"
      ref="buttons"
      type="button"
      role="tab"
      class="common_tab"
      :aria-selected="selected === tab.id"
      :aria-controls="`${id}_panel`"
      :tabindex="selected === tab.id ? 0 : -1"
      :data-testid="`tab_${tab.id}`"
      @click="selected = tab.id"
      @keydown="move($event, index)"
    >
      {{ tab.label }}
    </button>
  </div>
  <div
    :id="`${id}_panel`"
    class="common_tab_panel"
    role="tabpanel"
    :aria-labelledby="`${id}_${selected}`"
  >
    <slot />
  </div>
</template>

<style scoped lang="scss">

.common_tabs {
  @extend %fx_row;
  gap: $space_1;
  margin-bottom: $space_4;
  overflow-x: auto;
  border-bottom: $border_width solid var(--border);
}

.common_tab {
  flex-shrink: 0;
  min-height: $control_height;
  padding: $space_2 $space_4;
  border-bottom: $focus_width solid transparent;
  border-radius: $radius_small $radius_small 0 0;
  color: var(--muted);
  font-size: $font_control;
  font-weight: 600;

  &[aria-selected='true'] {
    border-bottom-color: var(--accent);
    color: var(--accent);
  }

  &:focus-visible {
    outline-offset: -$focus_width;
  }
}

.common_tab_panel {
  min-height: $tab_min_height;
}

</style>
