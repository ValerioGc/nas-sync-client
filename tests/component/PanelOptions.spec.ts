import { mount } from '@vue/test-utils';
import { beforeEach, expect, it } from 'vitest';
import PanelOptions from '@/components/PanelOptions.vue';
import { setLocale } from '@/i18n/i18n';
import type { PanelState } from '@/types';

beforeEach(() => setLocale('en'));

const options = (state: NonNullable<PanelState>, modelValue = false) =>
  mount(PanelOptions, { props: { state, modelValue } });

const NOTE = '[data-testid="panel_note"]';
const SWITCH = '[data-testid="options_panel"]';

it('is off at first, and says when the icon appears', async () => {
  const wrapper = options('inactive');
  expect(wrapper.find(NOTE).exists()).toBe(false);
  await wrapper.get(SWITCH).setValue(true);
  expect(wrapper.emitted('update:modelValue')).toEqual([[true]]);
  await wrapper.setProps({ modelValue: true });
  expect(wrapper.get(NOTE).text()).toContain('from the next login');
  expect(options('active', true).get(NOTE).text()).toBe('The icon is in the top bar');
});

it('cannot be turned on without a known GNOME, but can be turned off', () => {
  const wrapper = options('unsupported');
  expect(wrapper.get(NOTE).text()).toContain('versions 45 to 49');
  expect(wrapper.get(SWITCH).attributes('disabled')).toBeDefined();
  const enabled = options('unsupported', true);
  expect(enabled.get(SWITCH).attributes('disabled')).toBeUndefined();
});
