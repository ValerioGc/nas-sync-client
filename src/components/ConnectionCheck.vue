<script setup lang="ts">

import { computed, ref } from 'vue';
import { useI18n } from '@/i18n/i18n';
import { checkConnection, errorCode } from '@/services/client';
import type { CheckReport, ClientError } from '@/types';

import CommonSpinner from '@/components/common/CommonSpinner.vue';

const { t, errorText } = useI18n();

const report = ref<CheckReport | null>(null);
const error = ref<ClientError | null>(null);
const running = ref(false);

const failed = computed(() => report.value?.checks.some((check) => check.outcome === 'failed'));

async function run() {
  running.value = true;
  error.value = null;
  report.value = null;
  try {
    report.value = await checkConnection();
  } catch (reason) {
    error.value = errorCode(reason);
  } finally {
    running.value = false;
  }
}

</script>

<template>
  <div class="connection_check">
    <button
      type="button"
      class="secondary_button"
      :disabled="running"
      data-testid="check_connection"
      @click="run"
    >
      <CommonSpinner v-if="running" />
      {{ running ? t('checkRunning') : t('checkConnection') }}
    </button>

    <output class="check_result" data-testid="check_result">
      <template v-if="report">
        <strong :class="failed ? 'check_bad' : 'check_good'">
          {{ failed ? t('checkFailed') : t('checkPassed') }}
        </strong>
        <ul class="check_list">
          <li v-for="check in report.checks" :key="check.step" :data-testid="`check_${check.step}`">
            <span class="check_text">
              {{ t(`check_${check.step}`) }}
              <small v-if="check.detail">{{ check.detail }}</small>
              <small v-if="check.error" class="check_bad">{{ errorText(check.error) }}</small>
            </span>
            <span class="check_outcome" :class="`outcome_${check.outcome}`">
              {{ t(`outcome_${check.outcome}`) }}
            </span>
          </li>
        </ul>
        <span v-if="!report.active" class="hint">{{ t('checkInactive') }}</span>
        <span class="hint check_log">{{ t('checkLog') }} {{ report.log }}</span>
      </template>
    </output>
    <p v-if="error" class="error_message" role="alert">{{ errorText(error) }}</p>
  </div>
</template>

<style scoped lang="scss">

.connection_check {
  @extend %stack;
  align-items: flex-start;
  gap: $space_3;
  padding-top: $space_4;
  border-top: $border_width solid var(--border);
}

.check_result {
  @extend %stack;
  gap: $space_3;
  width: 100%;

  &:empty {
    display: none;
  }
}

.check_good {
  color: var(--success);
}

.check_bad {
  color: var(--danger);
}

.check_list {
  @include surface($radius: $radius_small);
  margin: 0;
  padding: 0;
  list-style: none;

  li {
    @extend %fx_between_center;
    gap: $space_4;
    padding: $space_3;

    & + li {
      border-top: $border_width solid var(--border);
    }
  }
}

.check_text {
  @extend %stack;
  gap: $space_1;
  min-width: 0;
  overflow-wrap: anywhere;

  small {
    font-size: $font_small;
  }

  small:not(.check_bad) {
    color: var(--muted);
    font-family: $font_mono;
  }
}

.check_outcome {
  @extend %status_dot;
  flex-shrink: 0;
}

.outcome_passed {
  color: var(--success);
  background: var(--success-soft);
}

.outcome_failed {
  color: var(--danger);
  background: var(--danger-soft);
}

.check_log {
  overflow-wrap: anywhere;
}

</style>
