import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { followWindowShape } from '@/services/windowShape';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const rounded = () => document.documentElement.hasAttribute('data-rounded');

async function resize() {
  window.dispatchEvent(new Event('resize'));
  await vi.runAllTimersAsync();
}

it('rounds the corners except while the window is maximized', async () => {
  vi.mocked(invoke).mockResolvedValue(true);
  await followWindowShape();
  expect(invoke).toHaveBeenCalledWith('window_rounded', undefined);
  expect(rounded()).toBe(true);

  vi.mocked(invoke).mockResolvedValue(false);
  await resize();
  expect(rounded()).toBe(false);

  vi.mocked(invoke).mockResolvedValue(true);
  await resize();
  expect(rounded()).toBe(true);

  vi.mocked(invoke).mockRejectedValue('denied');
  await resize();
  expect(rounded()).toBe(false);
});

it('reads the shape once when a change of size is over', async () => {
  vi.mocked(invoke).mockClear().mockResolvedValue(true);
  window.dispatchEvent(new Event('resize'));
  window.dispatchEvent(new Event('resize'));
  await resize();
  expect(invoke).toHaveBeenCalledTimes(1);
});
