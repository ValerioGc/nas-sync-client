import { mount } from '@vue/test-utils';
import { expect, it } from 'vitest';
import CommonTabs from '@/components/common/CommonTabs.vue';

const tabs = ['one', 'two', 'three'].map((id) => ({ id, label: id.toUpperCase() }));

it('names the open tab and moves between the tabs with the keyboard', async () => {
  const wrapper = mount(CommonTabs, {
    props: {
      label: 'Options',
      tabs,
      modelValue: 'one',
      'onUpdate:modelValue': (modelValue: string) => wrapper.setProps({ modelValue }),
    },
    attachTo: document.body,
  });
  const open = () => wrapper.get('[aria-selected="true"]');
  expect(open().text()).toBe('ONE');
  expect(wrapper.get('[role="tabpanel"]').attributes('aria-labelledby')).toBe(open().element.id);

  for (const [key, label] of [
    ['ArrowLeft', 'THREE'],
    ['ArrowRight', 'ONE'],
    ['ArrowRight', 'TWO'],
    ['End', 'THREE'],
    ['Home', 'ONE'],
    ['a', 'ONE'],
  ] as const) {
    await open().trigger('keydown', { key });
    expect(open().text()).toBe(label);
    expect(open().attributes('tabindex')).toBe('0');
  }
  await wrapper.get('[data-testid="tab_two"]').trigger('click');
  expect(open().text()).toBe('TWO');
  wrapper.unmount();
});
