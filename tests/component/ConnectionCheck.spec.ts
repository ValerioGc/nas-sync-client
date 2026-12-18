import { flushPromises, mount } from '@vue/test-utils';
import { beforeEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import ConnectionCheck from '@/components/ConnectionCheck.vue';
import { setLocale } from '@/i18n/i18n';
import type { CheckReport } from '@/types';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  setLocale('en');
});

const report = (overrides: Partial<CheckReport> = {}): CheckReport => ({
  checks: [
    { step: 'address', outcome: 'passed', error: null, detail: 'nas.local: 192.168.1.15' },
    { step: 'engine', outcome: 'passed', error: null, detail: '' },
  ],
  active: true,
  log: '/home/me/client.log',
  ...overrides,
});

async function checked(answer: () => Promise<unknown>) {
  vi.mocked(invoke).mockImplementation(answer);
  const wrapper = mount(ConnectionCheck);
  await wrapper.get('[data-testid="check_connection"]').trigger('click');
  await flushPromises();
  return wrapper;
}

it('says that the connection works, with its steps and the log', async () => {
  const wrapper = await checked(() => Promise.resolve(report()));
  expect(invoke).toHaveBeenCalledWith('check_connection', undefined);
  expect(wrapper.text()).toContain('The connection works');
  expect(wrapper.get('[data-testid="check_address"]').text()).toContain('192.168.1.15');
  expect(wrapper.text()).toContain('/home/me/client.log');
  expect(wrapper.text()).not.toContain('only with at least one active sync');
});

it('names the failed step and what was not checked', async () => {
  const wrapper = await checked(() =>
    Promise.resolve(
      report({
        active: false,
        checks: [
          { step: 'port', outcome: 'failed', error: 'sync_port_unreachable', detail: 'no answer' },
          { step: 'link', outcome: 'skipped', error: null, detail: '' },
        ],
      }),
    ),
  );
  expect(wrapper.text()).toContain('The connection failed');
  expect(wrapper.get('[data-testid="check_port"]').text()).toContain('cannot be reached');
  expect(wrapper.get('[data-testid="check_link"]').text()).toContain('Not checked');
  expect(wrapper.text()).toContain('only with at least one active sync');
});

it('waits for the answer and shows a refusal', async () => {
  let refuse: (reason: string) => void = () => undefined;
  const wrapper = await checked(
    () =>
      new Promise((_, reject) => {
        refuse = reject;
      }),
  );
  const button = wrapper.get('[data-testid="check_connection"]');
  expect(button.attributes('disabled')).toBeDefined();
  expect(button.text()).toContain('Checking');
  refuse('not_paired');
  await flushPromises();
  expect(button.attributes('disabled')).toBeUndefined();
  expect(wrapper.get('[role="alert"]').text()).toContain('no longer');
});
