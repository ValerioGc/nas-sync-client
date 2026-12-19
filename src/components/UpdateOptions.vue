<script setup lang="ts">

import { computed } from 'vue';
import { useI18n } from '@/i18n/i18n';
import type { MessageKey, UpdateAction, UpdateState, UpdateStatus } from '@/types';

import downloadIcon from '@/assets/icons/download.svg?no-inline';
import refreshIcon from '@/assets/icons/refresh.svg?no-inline';

interface Props {
  state: UpdateState;
}

const props = defineProps<Props>();

const emit = defineEmits<{ run: [action: UpdateAction] }>();

const { t } = useI18n();

const NOTES: Record<UpdateStatus, MessageKey> = {
  unavailable: 'updateUnavailable',
  idle: 'updateIdle',
  checking: 'updateChecking',
  current: 'updateCurrent',
  available: 'updateAvailable',
  downloading: 'updateDownloading',
  ready: 'updateReady',
  failed: 'updateFailed',
};

const ACTIONS: Partial<Record<UpdateStatus, UpdateAction>> = {
  available: 'install',
  downloading: 'install',
  ready: 'restart',
};

const LABELS: Record<UpdateAction, MessageKey> = {
  check: 'updateCheck',
  install: 'updateInstall',
  restart: 'updateRestart',
};

const action = computed(() => ACTIONS[props.state.status] ?? 'check');
const note = computed(() =>
  t(NOTES[props.state.status]).replace('{version}', props.state.latest ?? ''),
);
const waiting = computed(() =>
  ['unavailable', 'checking', 'downloading'].includes(props.state.status),
);

</script>

<template>
  <div class="options_card">
    <div class="update_row">
      <div class="update_text">
        <span class="update_version">{{ t('installedVersion') }} {{ state.version }}</span>
        <p class="hint" role="status" data-testid="update_note">{{ note }}</p>
      </div>
      <button
        type="button"
        :class="action === 'check' ? 'secondary_button' : 'primary_button'"
        :disabled="waiting"
        data-testid="update_action"
        @click="emit('run', action)"
      >
        <span
          class="icon"
          :style="{ '--icon_url': `url(${action === 'install' ? downloadIcon : refreshIcon})` }"
          aria-hidden="true"
        ></span>
        {{ t(LABELS[action]) }}
      </button>
    </div>
    <progress
      v-if="state.status === 'downloading'"
      class="update_progress"
      :value="state.progress ?? undefined"
      max="100"
      :aria-label="note"
    ></progress>
  </div>
</template>

<style scoped lang="scss">

.update_row {
  @extend %fx_between_center;
  gap: $space_4;

  button {
    flex-shrink: 0;
  }
}

.update_text {
  @extend %stack;
  gap: $space_1;
  min-width: 0;
}

.update_version {
  font-size: $font_body;
  font-weight: 600;
}

.update_progress {
  width: 100%;
  height: $space_2;
  accent-color: var(--accent-strong);
}

@include compact {
  .update_row {
    flex-direction: column;
    align-items: stretch;
  }
}

</style>
