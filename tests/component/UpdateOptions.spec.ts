import { mount } from '@vue/test-utils';
import { beforeEach, expect, it } from 'vitest';
import UpdateOptions from '@/components/UpdateOptions.vue';
import { setLocale } from '@/i18n/i18n';
import type { UpdateState } from '@/types';

beforeEach(() => setLocale('en'));

const options = (state: Partial<UpdateState>) =>
  mount(UpdateOptions, {
    props: { state: { status: 'idle', version: '0.9.2', latest: '1.0.0', ...state } },
  });

it.each([
  ['idle', 'New versions not searched yet', 'Check for updates', 'check'],
  ['current', 'No update available', 'Check for updates', 'check'],
  ['available', 'Version 1.0.0 available', 'Update', 'install'],
  ['ready', 'Version 1.0.0 ready, active once the app restarts', 'Restart', 'restart'],
  ['failed', 'The update failed', 'Check for updates', 'check'],
] as const)('in the state %s says "%s" and offers "%s"', async (status, note, label, action) => {
  const wrapper = options({ status });
  expect(wrapper.text()).toContain('Installed version 0.9.2');
  expect(wrapper.get('[data-testid="update_note"]').text()).toBe(note);
  expect(wrapper.get('button').text()).toBe(label);
  await wrapper.get('button').trigger('click');
  expect(wrapper.emitted('run')).toEqual([[action]]);
  expect(wrapper.find('progress').exists()).toBe(false);
});

it('offers nothing while it works and where updating from the app is not available', async () => {
  for (const status of ['unavailable', 'checking', 'downloading'] as const) {
    expect(options({ status }).get('button').attributes('disabled')).toBeDefined();
  }
  const wrapper = options({ status: 'downloading', progress: 40 });
  expect(wrapper.get('progress').attributes('value')).toBe('40');
  await wrapper.setProps({ state: { status: 'downloading', version: '0.9.2' } });
  expect(wrapper.get('progress').attributes('value')).toBeUndefined();
});
