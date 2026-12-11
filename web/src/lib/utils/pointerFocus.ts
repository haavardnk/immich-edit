export const CONTROL =
  'button, a[href], summary, input[type="checkbox"], input[type="radio"], [role="button"], [role="link"], [role="tab"], [role="radio"], [role="checkbox"], [role="switch"], [role="option"], [role="menuitem"], [role="combobox"]';
const OWNS_ARROWS =
  'input[type="checkbox"], input[type="radio"], [role="tab"], [role="radio"], [role="checkbox"], [role="switch"]';
const KEEPS_FOCUS = '[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"]';
const OVERLAY = `${KEEPS_FOCUS}, [data-popover-content]`;
const POINTER_FOCUS_MS = 100;

let pointerAt = -Infinity;
let pointerFocused: EventTarget | null = null;
let pressed: HTMLElement | null = null;
let opener: HTMLElement | null = null;

function pointerControl(target: EventTarget | null): HTMLElement | null {
  if (!(target instanceof Element)) return null;
  const el = target.closest<HTMLElement>(CONTROL);
  if (!el || el.closest(KEEPS_FOCUS)) return null;
  return el;
}

function inOverlay(target: EventTarget | null): boolean {
  return target instanceof Element && !!target.closest(OVERLAY);
}

export function isPointerFocused(target: EventTarget | null): boolean {
  return target !== null && target === pointerFocused && target === document.activeElement;
}

function notePointer(e: PointerEvent): void {
  pointerAt = e.timeStamp;
  pressed = pointerControl(e.target);
}

function noteKey(e: KeyboardEvent): void {
  pressed = null;
  if (e.key === 'Tab') opener = null;
}

function noteFocus(e: FocusEvent): void {
  const returned = e.target !== null && e.target === opener;
  if (!inOverlay(e.target)) opener = null;
  else if (!inOverlay(e.relatedTarget)) opener ??= pressed;
  pointerFocused = returned || e.timeStamp - pointerAt < POINTER_FOCUS_MS ? e.target : null;
}

function releasePointerFocus(e: MouseEvent): void {
  if (e.detail === 0) return;
  const el = pointerControl(e.target);
  if (el && isPointerFocused(el) && el.matches(OWNS_ARROWS)) el.blur();
}

function isPointerActivation(e: KeyboardEvent): boolean {
  if (e.key !== 'Enter' && e.key !== ' ') return false;
  const el = pointerControl(e.target);
  return !!el && isPointerFocused(el);
}

export function yieldPointerKeys(props: Record<string, unknown>): Record<string, unknown> {
  const keydown = props.onkeydown;
  if (typeof keydown !== 'function') return props;
  return {
    ...props,
    onkeydown: (e: KeyboardEvent) => {
      if (!isPointerActivation(e)) keydown(e);
    }
  };
}

function guardControlKeys(e: KeyboardEvent): void {
  if (!isPointerActivation(e)) return;
  window.addEventListener(
    'keydown',
    (last) => {
      if (last === e) e.preventDefault();
    },
    { once: true }
  );
}

export function installFocusPolicy(): () => void {
  document.addEventListener('pointerdown', notePointer, { capture: true });
  document.addEventListener('focusin', noteFocus, { capture: true });
  document.addEventListener('click', releasePointerFocus);
  window.addEventListener('keydown', guardControlKeys, { capture: true });
  window.addEventListener('keydown', noteKey, { capture: true });
  return () => {
    document.removeEventListener('pointerdown', notePointer, { capture: true });
    document.removeEventListener('focusin', noteFocus, { capture: true });
    document.removeEventListener('click', releasePointerFocus);
    window.removeEventListener('keydown', guardControlKeys, { capture: true });
    window.removeEventListener('keydown', noteKey, { capture: true });
  };
}
