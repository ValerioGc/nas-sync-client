<script setup lang="ts">

import { computed } from 'vue';
import { useI18n } from '@/i18n/i18n';
import type { PanelState } from '@/types';

import CommonSwitch from '@/components/common/CommonSwitch.vue';

interface Props {
  state: NonNullable<PanelState>;
}

const props = defineProps<Props>();

const enabled = defineModel<boolean>({ required: true });

const { t } = useI18n();

const note = computed(() => {
  if (props.state === 'unsupported') {
    return t('panelUnsupported');
  }
  if (!enabled.value) {
    return '';
  }
  return props.state === 'active' ? t('panelActive') : t('panelLogin');
});

</script>

<template>
  <CommonSwitch
    v-model="enabled"
    :label="t('panel')"
    :hint="t('panelHint')"
    :disabled="state === 'unsupported' && !enabled"
    testid="options_panel"
  />
  <p v-if="note" class="hint" role="status" data-testid="panel_note">{{ note }}</p>
</template>
