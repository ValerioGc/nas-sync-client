<script setup lang="ts">

import { computed, onMounted, ref } from 'vue';
import { useI18n } from '@/i18n/i18n';
import { formatFingerprint, getPanelState, getUpdateState } from '@/services/client';
import type { ClientError, LinkView, PanelState, Preferences, UpdateState } from '@/types';

import AppearanceOptions from '@/components/AppearanceOptions.vue';
import CommonModal from '@/components/common/CommonModal.vue';
import CommonSwitch from '@/components/common/CommonSwitch.vue';
import CommonTabs from '@/components/common/CommonTabs.vue';
import ConfirmModal from '@/components/common/ConfirmModal.vue';
import ConnectionCheck from '@/components/ConnectionCheck.vue';
import PanelOptions from '@/components/PanelOptions.vue';
import UpdateOptions from '@/components/UpdateOptions.vue';

type Tab = 'general' | 'panel' | 'bandwidth' | 'connection' | 'updates';

interface Props {
  link: LinkView | null;
  preferences: Preferences;
  busy: boolean;
  error: ClientError | null;
}

const props = defineProps<Props>();

const emit = defineEmits<{
  close: [];
  move: [host: string, port: number];
  disconnect: [];
  save: [preferences: Preferences];
}>();

const { t, errorText } = useI18n();

const host = ref(props.link?.host ?? '');
const port = ref(props.link?.port ?? 443);
const draft = ref<Preferences>({ ...props.preferences });
const confirming = ref(false);
const chosen = ref<Tab>('general');
const panel = ref<PanelState>(null);
const update = ref<UpdateState | null>(null);

const tabs = computed(() => {
  const all: { id: Tab; label: string; shown: boolean }[] = [
    { id: 'general', label: t('generalSection'), shown: true },
    { id: 'panel', label: t('panelSection'), shown: Boolean(panel.value) },
    { id: 'bandwidth', label: t('bandwidthSection'), shown: true },
    { id: 'connection', label: t('connectionSection'), shown: Boolean(props.link) },
    { id: 'updates', label: t('updatesSection'), shown: Boolean(update.value) },
  ];
  return all.filter((tab) => tab.shown);
});

const tab = computed<Tab>({
  get: () => (tabs.value.some(({ id }) => id === chosen.value) ? chosen.value : 'general'),
  set: (value) => {
    chosen.value = value;
  },
});

onMounted(async () => {
  [panel.value, update.value] = await Promise.all([
    getPanelState().catch(() => null),
    getUpdateState().catch(() => null),
  ]);
});

const limit = (value: number) => Math.min(Math.max(Math.floor(Number(value) || 0), 0), 1_048_576);

function save() {
  emit('save', {
    ...draft.value,
    maxSendKbps: limit(draft.value.maxSendKbps),
    maxRecvKbps: limit(draft.value.maxRecvKbps),
  });
}

function disconnect() {
  confirming.value = false;
  emit('disconnect');
}

</script>

<template>
  <CommonModal :title="t('optionsTitle')" @close="emit('close')">
    <CommonTabs v-model="tab" :label="t('optionsTitle')" :tabs="tabs">
      <form
        v-show="tab !== 'connection' && tab !== 'updates'"
        id="options_form"
        class="options_card"
        @submit.prevent="save"
      >
        <template v-if="tab === 'general'">
          <AppearanceOptions />
          <CommonSwitch
            v-model="draft.notifications"
            :label="t('notifications')"
            :hint="t('notificationsHint')"
            testid="options_notifications"
          />
          <CommonSwitch
            v-model="draft.autostart"
            :label="t('autostart')"
            testid="options_autostart"
          />
          <CommonSwitch
            v-if="draft.autostart"
            v-model="draft.startMinimized"
            :label="t('startMinimized')"
            :hint="t('startMinimizedHint')"
            testid="options_minimized"
          />
        </template>
        <PanelOptions v-else-if="tab === 'panel' && panel" v-model="draft.panel" :state="panel" />
        <template v-else-if="tab === 'bandwidth'">
          <div class="field_row">
            <label class="field field_wide">
              {{ t('maxSend') }}
              <input
                v-model.number="draft.maxSendKbps"
                name="max_send"
                type="number"
                min="0"
                data-testid="options_send"
              />
            </label>
            <label class="field field_wide">
              {{ t('maxRecv') }}
              <input v-model.number="draft.maxRecvKbps" name="max_recv" type="number" min="0" />
            </label>
          </div>
          <p class="hint">{{ t('bandwidthHint') }}</p>
        </template>
      </form>

      <div v-if="tab === 'connection' && link" class="options_card">
        <dl class="link_details">
          <div>
            <dt>{{ t('computerName') }}</dt>
            <dd>{{ link.name }}</dd>
          </div>
          <div>
            <dt>{{ t('fingerprint') }}</dt>
            <dd class="fingerprint">{{ formatFingerprint(link.fingerprint) }}</dd>
          </div>
        </dl>
        <form class="field_row" @submit.prevent="emit('move', host, Number(port))">
          <label class="field field_wide">
            {{ t('nasAddress') }}
            <input v-model="host" name="nas_host" autocomplete="off" data-testid="options_host" />
          </label>
          <label class="field">
            {{ t('httpsPort') }}
            <input v-model.number="port" name="nas_port" type="number" min="1" max="65535" />
          </label>
          <button
            type="submit"
            class="secondary_button"
            :disabled="busy || !host.trim()"
            data-testid="options_move"
          >
            {{ t('changeAddress') }}
          </button>
        </form>
        <p class="hint">{{ t('moveHint') }}</p>
        <ConnectionCheck />
      </div>

      <UpdateOptions v-else-if="tab === 'updates' && update" :state="update" />
    </CommonTabs>

    <p v-if="error" class="error_message" role="alert">{{ errorText(error) }}</p>

    <div class="modal_actions">
      <button
        v-if="tab === 'connection'"
        type="button"
        class="secondary_button danger_text"
        :disabled="busy"
        data-testid="options_disconnect"
        @click="confirming = true"
      >
        {{ t('disconnect') }}
      </button>
      <button
        type="submit"
        form="options_form"
        class="primary_button"
        :disabled="busy"
        data-testid="options_save"
      >
        {{ t('save') }}
      </button>
    </div>

    <ConfirmModal
      v-if="confirming"
      :title="t('disconnectTitle')"
      :description="t('disconnectDescription')"
      :action="t('disconnect')"
      :busy="busy"
      @close="confirming = false"
      @confirm="disconnect"
    />
  </CommonModal>
</template>

<style scoped lang="scss">

.link_details {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: $space_3;
  margin: 0;

  div {
    @extend %stack;
    gap: $space_1;
    min-width: 0;
  }

  dt {
    @extend %muted_label;
  }

  dd {
    margin: 0;
  }
}

.fingerprint {
  font-family: $font_mono;
  font-size: $font_small;
  overflow-wrap: anywhere;
}

.field_row {
  @extend %fx_row;
  align-items: flex-end;
  gap: $space_3;

  .field {
    width: $port_field_width;
  }

  .field_wide {
    flex: 1;
  }
}

.error_message {
  margin: $space_4 0 0;
}

.modal_actions {
  margin-top: $space_6;

  // Disconnecting stays apart from saving, at the other end.
  .danger_text {
    margin-right: auto;
  }
}

@include compact {
  .link_details {
    grid-template-columns: minmax(0, 1fr);
  }

  .field_row {
    flex-direction: column;
    align-items: stretch;

    .field {
      width: 100%;
    }
  }
}

</style>
