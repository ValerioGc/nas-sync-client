import { flushPromises, mount } from '@vue/test-utils';
import { beforeEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import OptionsModal from '@/components/OptionsModal.vue';
import { setLocale } from '@/i18n/i18n';
import { answer, snapshot } from '@tests/fixtures';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

beforeEach(() => {
  setLocale('en');
  vi.mocked(invoke).mockReset();
  answer({ panel_state: null, update_state: { status: 'unavailable', version: '0.9.2' } });
});

const state = snapshot();
const props = { link: state.link!, preferences: state.preferences, busy: false, error: null };
const find = (testid: string) =>
  document.body.querySelector<HTMLInputElement>(`[data-testid="${testid}"]`);
const tabs = () =>
  [...document.body.querySelectorAll('[role="tab"]')].map((tab) => tab.textContent);

async function open(tab: string) {
  find(`tab_${tab}`)?.click();
  await flushPromises();
}

it('splits the options in tabs and shows only the ones this computer can use', async () => {
  const wrapper = mount(OptionsModal, { props });
  await flushPromises();
  expect(tabs()).toEqual(['General', 'Bandwidth', 'Connection', 'Updates']);
  expect(find('options_send')).toBeNull();
  expect(find('options_disconnect')).toBeNull();
  await open('updates');
  expect(find('update_note')?.textContent).toContain('not available yet');
  await open('connection');
  expect(find('options_disconnect')).not.toBeNull();
  await wrapper.setProps({ link: null });
  expect(find('options_notifications')).not.toBeNull();
  wrapper.unmount();

  answer({ panel_state: 'inactive', update_state: () => Promise.reject(new Error('busy')) });
  const linux = mount(OptionsModal, { props: { ...props, link: null } });
  await flushPromises();
  expect(tabs()).toEqual(['General', 'GNOME extension', 'Bandwidth']);
  await open('panel');
  expect(find('options_panel')?.checked).toBe(false);
  linux.unmount();

  answer({ panel_state: () => Promise.reject(new Error('busy')) });
  const unknown = mount(OptionsModal, { props: { ...props, link: null } });
  await flushPromises();
  expect(tabs()).toHaveLength(2);
  unknown.unmount();
});

it('moves the link to a new address of the same NAS', async () => {
  const wrapper = mount(OptionsModal, { props });
  await flushPromises();
  await open('connection');
  expect(document.body.textContent).toContain('AB:AB');
  const host = find('options_host')!;
  host.value = 'nas.local';
  host.dispatchEvent(new Event('input'));
  find('options_move')?.closest('form')?.dispatchEvent(new Event('submit'));
  expect(wrapper.emitted('move')).toEqual([['nas.local', 443]]);
  wrapper.unmount();
});

it('offers the appearance and the preferences before a NAS is linked', async () => {
  const wrapper = mount(OptionsModal, { props: { ...props, link: null } });
  await flushPromises();
  expect(document.getElementById('theme')).not.toBeNull();
  expect(document.getElementById('language')).not.toBeNull();
  expect(find('options_save')).not.toBeNull();
  expect(find('options_host')).toBeNull();
  expect(find('options_disconnect')).toBeNull();
  wrapper.unmount();
});

it('saves the preferences within their limits', async () => {
  const wrapper = mount(OptionsModal, { props });
  await flushPromises();
  find('options_notifications')?.click();
  expect(find('options_minimized')).toBeNull();
  find('options_autostart')?.click();
  await flushPromises();
  expect(find('options_minimized')?.checked).toBe(true);
  find('options_minimized')?.click();
  await open('bandwidth');
  const send = find('options_send')!;
  send.value = '99999999';
  send.dispatchEvent(new Event('input'));
  await flushPromises();

  expect(find('options_save')?.getAttribute('form')).toBe('options_form');
  document.getElementById('options_form')?.dispatchEvent(new Event('submit'));
  expect(wrapper.emitted('save')).toEqual([
    [
      {
        notifications: false,
        autostart: true,
        startMinimized: false,
        panel: false,
        maxSendKbps: 1_048_576,
        maxRecvKbps: 0,
      },
    ],
  ]);
  wrapper.unmount();
});

it('disconnects only once confirmed, and shows a refusal', async () => {
  const wrapper = mount(OptionsModal, { props: { ...props, error: 'trust_changed' } });
  await flushPromises();
  expect(document.body.textContent).toContain('does not match the confirmed one');
  await open('connection');
  find('options_disconnect')?.click();
  await flushPromises();
  expect(document.body.textContent).toContain('The syncs of this computer end');
  find('confirm_action')?.click();
  await flushPromises();
  expect(wrapper.emitted('disconnect')).toHaveLength(1);
  expect(document.body.textContent).not.toContain('The syncs of this computer end');
  find('options_disconnect')?.click();
  await flushPromises();
  const cancel = [...document.body.querySelectorAll('button')].find(
    (button) => button.textContent?.trim() === 'Cancel',
  );
  cancel?.click();
  await flushPromises();
  expect(document.body.textContent).not.toContain('The syncs of this computer end');
  expect(wrapper.emitted('disconnect')).toHaveLength(1);
  wrapper.unmount();
});
