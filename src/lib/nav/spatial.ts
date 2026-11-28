// Spatial (D-pad) navigation and Gamepad API bridge for Steam Deck.
//
// - Arrow keys / D-pad / left stick move focus to the nearest focusable
//   element in that direction (geometry based, like a TV UI).
// - A / Enter activates, B / Escape goes back (or closes a dialog),
// - L1 / R1 cycle sidebar sections; L2 / R2 page up/down.
// Steam Input's default template also sends arrows/Enter/Escape as keys, so
// both paths converge on the same handlers.

type Dir = "up" | "down" | "left" | "right";

/** Marks `el` as the navigation target so the ring shows even if the window is unfocused. */
function markCurrent(el: HTMLElement) {
  document.querySelectorAll("[data-nav-current]").forEach((x) => x !== el && x.removeAttribute("data-nav-current"));
  el.setAttribute("data-nav-current", "");
}

function focusEl(el: HTMLElement, preventScroll = false) {
  el.focus({ preventScroll });
  markCurrent(el);
}

const FOCUSABLE =
  'button:not([disabled]), a[href], input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"]), [data-nav]';

function scope(): ParentNode {
  // A modal dialog traps navigation.
  const dialogs = document.querySelectorAll<HTMLElement>("[data-nav-trap]");
  return dialogs.length ? dialogs[dialogs.length - 1] : document;
}

function visible(el: HTMLElement): boolean {
  const r = el.getBoundingClientRect();
  if (r.width === 0 || r.height === 0) return false;
  const style = getComputedStyle(el);
  return style.visibility !== "hidden" && style.display !== "none";
}

function candidates(): HTMLElement[] {
  return Array.from(scope().querySelectorAll<HTMLElement>(FOCUSABLE)).filter(visible);
}

function center(r: DOMRect) {
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
}

export function moveFocus(dir: Dir): boolean {
  const all = candidates();
  const current = document.activeElement as HTMLElement | null;
  if (!current || current === document.body || !all.includes(current)) {
    const first = scope().querySelector<HTMLElement>("[data-nav-default]") ?? all.find((e) => e.closest("main")) ?? all[0];
    if (first) focusEl(first);
    first?.scrollIntoView({ block: "nearest", inline: "nearest" });
    return !!first;
  }
  const from = current.getBoundingClientRect();
  const c = center(from);
  let best: HTMLElement | null = null;
  let bestScore = Infinity;
  for (const el of all) {
    if (el === current) continue;
    const r = el.getBoundingClientRect();
    const t = center(r);
    const dx = t.x - c.x;
    const dy = t.y - c.y;
    let primary: number;
    let secondary: number;
    switch (dir) {
      case "up":
        if (r.bottom > from.top + 4) continue;
        primary = from.top - r.bottom;
        secondary = Math.abs(dx);
        break;
      case "down":
        if (r.top < from.bottom - 4) continue;
        primary = r.top - from.bottom;
        secondary = Math.abs(dx);
        break;
      case "left":
        if (r.right > from.left + 4) continue;
        primary = from.left - r.right;
        secondary = Math.abs(dy);
        break;
      case "right":
        if (r.left < from.right - 4) continue;
        primary = r.left - from.right;
        secondary = Math.abs(dy);
        break;
    }
    // Strongly prefer elements aligned with the current one.
    const overlap =
      dir === "up" || dir === "down"
        ? Math.min(r.right, from.right) - Math.max(r.left, from.left)
        : Math.min(r.bottom, from.bottom) - Math.max(r.top, from.top);
    const score = Math.max(primary, 0) + secondary * (overlap > 0 ? 0.3 : 2.5);
    if (score < bestScore) {
      bestScore = score;
      best = el;
    }
  }
  if (best) {
    focusEl(best, true);
    best.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
    return true;
  }
  return false;
}

function isTextField(el: Element | null): boolean {
  if (!el) return false;
  if (el instanceof HTMLTextAreaElement) return true;
  if (el instanceof HTMLInputElement) {
    return !["checkbox", "radio", "button", "submit", "range"].includes(el.type);
  }
  return (el as HTMLElement).isContentEditable;
}

export interface NavHandlers {
  back: () => void;
  section: (delta: 1 | -1) => void;
}

function markKeys() {
  document.body.classList.add("nav-keys");
  document.body.classList.remove("nav-pointer");
}

function markPointer() {
  document.body.classList.remove("nav-keys");
  document.body.classList.add("nav-pointer");
}

export function installNavigation(h: NavHandlers): () => void {
  const onKey = (e: KeyboardEvent) => {
    const active = document.activeElement;
    const text = isTextField(active);
    const select = active instanceof HTMLSelectElement;
    const map: Record<string, Dir> = { ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right" };
    const dir = map[e.key];
    if (dir) {
      // Let text fields keep left/right, and selects keep up/down.
      if ((text && (dir === "left" || dir === "right")) || (select && (dir === "up" || dir === "down"))) return;
      markKeys();
      if (moveFocus(dir)) e.preventDefault();
      return;
    }
    if (e.key === "Escape") {
      if (text) {
        (active as HTMLElement).blur();
        return;
      }
      if (document.querySelector("[data-nav-trap]")) return; // dialogs handle their own Escape
      markKeys();
      h.back();
      e.preventDefault();
    } else if (!text && (e.key === "[" || e.key === "q" || e.key === "Q")) {
      // Keyboard equivalents of L1/R1, so Steam Input keyboard layouts work too.
      markKeys();
      h.section(-1);
      e.preventDefault();
    } else if (!text && (e.key === "]" || e.key === "e" || e.key === "E")) {
      markKeys();
      h.section(1);
      e.preventDefault();
    } else if (e.key === "Tab") {
      markKeys();
    } else if (e.key === "Enter" && active instanceof HTMLElement && active.dataset.nav !== undefined && !text) {
      active.click();
      e.preventDefault();
    }
  };
  const onPointer = () => markPointer();
  // Mark the focused element explicitly so the focus ring stays visible even when
  // the window itself loses focus (Steam overlay, on-screen keyboard).
  const onFocusIn = (e: FocusEvent) => {
    if (e.target instanceof HTMLElement) markCurrent(e.target);
  };
  document.addEventListener("focusin", onFocusIn);
  window.addEventListener("keydown", onKey);
  window.addEventListener("pointerdown", onPointer, { passive: true });
  window.addEventListener("wheel", onPointer, { passive: true });

  // ── Gamepad polling ────────────────────────────────────────────────
  // Polls only while a controller is connected and the window is visible, so
  // the app uses no CPU per frame when idle.
  let raf = 0;
  let running = false;
  const anyPad = () => Array.from(navigator.getGamepads ? navigator.getGamepads() : []).some((p) => p && p.connected);
  const held = new Map<string, number>();
  const REPEAT_DELAY = 380;
  const REPEAT_RATE = 110;
  const press = (id: string, pressed: boolean, now: number, action: () => void, repeat = false) => {
    if (!pressed) {
      held.delete(id);
      return;
    }
    const since = held.get(id);
    if (since === undefined) {
      held.set(id, now);
      action();
    } else if (repeat && now - since > REPEAT_DELAY) {
      held.set(id, now - REPEAT_DELAY + REPEAT_RATE);
      action();
    }
  };
  const nav = (d: Dir) => () => {
    markKeys();
    moveFocus(d);
  };
  const tick = (now: number) => {
    if (document.hidden || !anyPad()) {
      running = false;
      held.clear();
      return;
    }
    const pads = navigator.getGamepads ? navigator.getGamepads() : [];
    for (const pad of pads) {
      if (!pad || !pad.connected) continue;
      const b = (i: number) => !!pad.buttons[i]?.pressed;
      const ax = pad.axes[0] ?? 0;
      const ay = pad.axes[1] ?? 0;
      press(`${pad.index}u`, b(12) || ay < -0.6, now, nav("up"), true);
      press(`${pad.index}d`, b(13) || ay > 0.6, now, nav("down"), true);
      press(`${pad.index}l`, b(14) || ax < -0.6, now, nav("left"), true);
      press(`${pad.index}r`, b(15) || ax > 0.6, now, nav("right"), true);
      press(`${pad.index}a`, b(0), now, () => {
        markKeys();
        const el = document.activeElement as HTMLElement | null;
        if (el && el !== document.body) el.click();
        else moveFocus("down");
      });
      press(`${pad.index}b`, b(1), now, () => {
        markKeys();
        const trap = document.querySelector<HTMLElement>("[data-nav-trap]");
        if (trap) trap.dispatchEvent(new CustomEvent("nav-close", { bubbles: true }));
        else h.back();
      });
      press(`${pad.index}lb`, b(4), now, () => h.section(-1));
      press(`${pad.index}rb`, b(5), now, () => h.section(1));
      const main = document.querySelector("main");
      press(`${pad.index}lt`, b(6), now, () => main?.scrollBy({ top: -500, behavior: "smooth" }), true);
      press(`${pad.index}rt`, b(7), now, () => main?.scrollBy({ top: 500, behavior: "smooth" }), true);
      // Right stick scrolls content.
      const ry = pad.axes[3] ?? 0;
      if (Math.abs(ry) > 0.25) main?.scrollBy({ top: ry * 18 });
    }
    raf = requestAnimationFrame(tick);
  };
  const start = () => {
    if (!running && !document.hidden && anyPad()) {
      running = true;
      raf = requestAnimationFrame(tick);
    }
  };
  start();
  window.addEventListener("gamepadconnected", start);
  document.addEventListener("visibilitychange", start);

  return () => {
    window.removeEventListener("keydown", onKey);
    window.removeEventListener("pointerdown", onPointer);
    window.removeEventListener("wheel", onPointer);
    window.removeEventListener("gamepadconnected", start);
    document.removeEventListener("focusin", onFocusIn);
    document.removeEventListener("visibilitychange", start);
    cancelAnimationFrame(raf);
    running = false;
  };
}
