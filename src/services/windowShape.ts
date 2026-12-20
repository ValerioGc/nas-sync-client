import { isWindowRounded } from '@/services/client';

/** Time for a window that is changing size to reach its final state. */
const SETTLED_MS = 60;

async function readShape() {
  const rounded = await isWindowRounded().catch(() => false);
  document.documentElement.toggleAttribute('data-rounded', rounded);
}

/** Rounds the corners of the window, except while it is maximized or fills the screen. */
export function followWindowShape() {
  let timer: ReturnType<typeof setTimeout> | undefined;
  window.addEventListener('resize', () => {
    clearTimeout(timer);
    timer = setTimeout(readShape, SETTLED_MS);
  });
  return readShape();
}
