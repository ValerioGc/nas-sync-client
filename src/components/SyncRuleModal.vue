<script setup lang="ts">

import { computed, onMounted, ref, useTemplateRef } from 'vue';
import { useI18n } from '@/i18n/i18n';
import { pickFolder } from '@/services/client';
import type { ClientError, NewSync, SyncChange, SyncMode, SyncView } from '@/types';
import CommonModal from '@/components/common/CommonModal.vue';
import NasFolderBrowser from '@/components/NasFolderBrowser.vue';
import arrowIcon from '@/assets/icons/arrow-right.svg?no-inline';
import arrowsIcon from '@/assets/icons/arrows.svg?no-inline';
import checkIcon from '@/assets/icons/check.svg?no-inline';
import computerIcon from '@/assets/icons/computer.svg?no-inline';
import folderIcon from '@/assets/icons/folder.svg?no-inline';
import serverIcon from '@/assets/icons/server.svg?no-inline';

interface Props {
  sync?: SyncView | null;
  busy: boolean;
  error: ClientError | null;
}

const props = defineProps<Props>();

const emit = defineEmits<{
  close: [];
  create: [sync: NewSync];
  change: [id: string, change: SyncChange];
}>();

const { t, errorText } = useI18n();

const MODES: SyncMode[] = ['two-way', 'pc-to-nas', 'nas-to-pc'];
const field = useTemplateRef<HTMLInputElement>('field');
const name = ref(props.sync?.name ?? '');
const pcPath = ref(props.sync?.pcPath ?? '');
const nasPath = ref(props.sync?.nasPath ?? '');
const mode = ref<SyncMode>(props.sync?.mode ?? 'two-way');

const ready = computed(
  () =>
    name.value.trim().length > 0 &&
    pcPath.value.length > 0 &&
    (props.sync ? true : nasPath.value.includes('/')),
);

async function browse() {
  const folder = await pickFolder().catch(() => null);
  if (folder) {
    pcPath.value = folder;
    if (!name.value.trim()) {
      name.value = folder.split(/[\\/]/).findLast(Boolean) ?? '';
    }
  }
}

function save() {
  if (!ready.value || props.busy) {
    return;
  }
  if (props.sync) {
    emit('change', props.sync.id, {
      name: name.value.trim(),
      pcPath: pcPath.value,
      mode: mode.value,
    });
  } else {
    emit('create', {
      name: name.value.trim(),
      nasPath: nasPath.value,
      pcPath: pcPath.value,
      mode: mode.value,
    });
  }
}

onMounted(() => field.value?.focus());

</script>

<template>
  <CommonModal :title="sync ? t('editSyncTitle') : t('newSyncTitle')" @close="emit('close')">
    <form class="rule_form" @submit.prevent="save">
      <label class="field">
        {{ t('name') }}
        <input ref="field" v-model="name" maxlength="80" data-testid="rule_name" />
      </label>

      <div class="field">
        {{ t('pcFolder') }}
        <div class="picker">
          <span class="picker_path" :class="{ empty: !pcPath }" :title="pcPath">
            <span
              class="icon"
              :style="{ '--icon_url': `url(${computerIcon})` }"
              aria-hidden="true"
            ></span>
            <span class="picker_label" data-testid="rule_pc_path">
              {{ pcPath || t('noFolder') }}
            </span>
          </span>
          <button type="button" class="secondary_button" data-testid="rule_browse" @click="browse">
            <span
              class="icon"
              :style="{ '--icon_url': `url(${folderIcon})` }"
              aria-hidden="true"
            ></span>
            {{ t('browse') }}
          </button>
        </div>
      </div>

      <div class="field">
        {{ t('nasFolder') }}
        <template v-if="sync">
          <span class="picker_path fixed" :title="sync.nasLabel">
            <span
              class="icon"
              :style="{ '--icon_url': `url(${serverIcon})` }"
              aria-hidden="true"
            ></span>
            <span class="picker_label">{{ sync.nasLabel }}</span>
          </span>
          <small class="hint">{{ t('nasFolderFixed') }}</small>
        </template>
        <NasFolderBrowser v-else v-model="nasPath" />
      </div>

      <fieldset class="modes">
        <legend>{{ t('mode') }}</legend>
        <label v-for="item in MODES" :key="item" class="mode_option">
          <input v-model="mode" type="radio" name="mode" :value="item" />
          <span class="mode_card">
            <span class="mode_route" aria-hidden="true">
              <span class="icon" :style="{ '--icon_url': `url(${computerIcon})` }"></span>
              <span
                class="icon mode_arrow"
                :class="{ reversed: item === 'nas-to-pc' }"
                :style="{ '--icon_url': `url(${item === 'two-way' ? arrowsIcon : arrowIcon})` }"
              ></span>
              <span class="icon" :style="{ '--icon_url': `url(${serverIcon})` }"></span>
              <span class="mode_check">
                <span class="icon" :style="{ '--icon_url': `url(${checkIcon})` }"></span>
              </span>
            </span>
            <strong>{{ t(`mode_${item}`) }}</strong>
            <small class="hint">{{ t(`modeHint_${item}`) }}</small>
          </span>
        </label>
      </fieldset>

      <p v-if="error" class="error_message" role="alert">{{ errorText(error) }}</p>

      <div class="modal_actions">
        <button type="button" class="secondary_button" @click="emit('close')">
          {{ t('cancel') }}
        </button>
        <button
          type="submit"
          class="primary_button"
          :disabled="busy || !ready"
          data-testid="rule_save"
        >
          {{ t('save') }}
        </button>
      </div>
    </form>
  </CommonModal>
</template>

<style scoped lang="scss">

.rule_form {
  @extend %stack;
  gap: $space_4;

  .field input {
    font-size: $font_body;
  }
}

.picker {
  @extend %fx_base;
  gap: $space_2;
}

.picker_path {
  @extend %fx_base;
  @include surface($background: var(--surface-soft), $radius: $radius_small);
  flex: 1;
  gap: $space_3;
  min-width: 0;
  min-height: $control_height;
  padding: $space_2 $space_3;
  font-size: $font_body;
  font-weight: 400;

  .icon {
    color: var(--muted);
  }

  &.empty {
    color: var(--muted);
  }

  &.fixed {
    border-style: dashed;
    background: transparent;
  }
}

.picker_label {
  @extend %text_ellipsis;
}

.modes {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: $space_3;
  border: 0;

  legend {
    margin-bottom: $space_2;
    font-size: $font_small;
    font-weight: 600;
  }
}

.mode_option {
  position: relative;
  display: grid;
  cursor: pointer;

  input {
    @extend %visually_hidden;
    min-height: 0;
  }

  input:checked + .mode_card {
    border-color: var(--accent);
    background: var(--accent-soft);

    .mode_route {
      color: var(--accent);
    }

    .mode_check {
      border-color: var(--accent-strong);
      background: var(--accent-strong);
      color: var(--on-accent);
    }
  }

  input:focus-visible + .mode_card {
    @include focus-ring;
  }

  input:not(:checked) + .mode_card:hover {
    border-color: var(--accent-border);
    background: var(--surface-hover);
  }
}

.mode_card {
  @include surface($background: var(--surface-soft));
  @extend %stack;
  @extend %control_transition;
  gap: $space_1;
  padding: $space_4;
}

.mode_route {
  @extend %fx_base;
  gap: $space_2;
  margin-bottom: $space_2;
  color: var(--muted);
}

.mode_arrow {
  @include square($space_4);

  &.reversed {
    transform: scaleX(-1);
  }
}

.mode_check {
  @include square($space_5);
  display: grid;
  place-items: center;
  margin-left: auto;
  border: $border_width solid var(--muted);
  border-radius: $radius_round;
  color: transparent;

  .icon {
    @include square($space_3);
  }
}

@include compact {
  .modes {
    grid-template-columns: minmax(0, 1fr);
  }
}

.error_message {
  margin: 0;
}

</style>
