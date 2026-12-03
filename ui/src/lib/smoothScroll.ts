// Global smooth momentum wheel scrolling for all scrollable containers.
// Turns discrete notched mouse-wheel steps into frame-rate-independent
// exponential gliding inertia without breaking scrollbar drags or auto-scroll.

interface ScrollAnimState {
  currentTop: number;
  targetTop: number;
  currentLeft: number;
  targetLeft: number;
  lastWrittenTop: number;
  lastWrittenLeft: number;
  lastTs: number;
  speed: number;
  isBlurring: boolean;
  rafId: number | null;
}

const scrollStates = new WeakMap<HTMLElement, ScrollAnimState>();

const SCROLLABLE_OVERFLOW = new Set(['auto', 'scroll', 'overlay']);

function isScrollableOverflow(val: string): boolean {
  return SCROLLABLE_OVERFLOW.has(val);
}

function clamp(v: number, min: number, max: number): number {
  return v < min ? min : v > max ? max : v;
}

function getEffectiveTargetTop(el: HTMLElement): number {
  const st = scrollStates.get(el);
  if (st && st.rafId !== null && Math.abs(el.scrollTop - st.lastWrittenTop) <= 3) {
    return st.targetTop;
  }
  return el.scrollTop;
}

function getEffectiveTargetLeft(el: HTMLElement): number {
  const st = scrollStates.get(el);
  if (st && st.rafId !== null && Math.abs(el.scrollLeft - st.lastWrittenLeft) <= 3) {
    return st.targetLeft;
  }
  return el.scrollLeft;
}

function findScrollableContainer(
  startTarget: EventTarget | null,
  dx: number,
  dy: number
): { el: HTMLElement; scrollX: boolean; scrollY: boolean } | null {
  let node: Node | null = startTarget instanceof Node ? startTarget : null;
  let el: HTMLElement | null =
    node instanceof HTMLElement ? node : node?.parentElement ?? null;

  while (el && el !== document.documentElement && el !== document.body) {
    if (el.hasAttribute('data-native-scroll')) {
      return null;
    }

    const style = window.getComputedStyle(el);
    const maxTop = Math.max(0, el.scrollHeight - el.clientHeight);
    const maxLeft = Math.max(0, el.scrollWidth - el.clientWidth);

    const canOverflowY = isScrollableOverflow(style.overflowY) && maxTop > 1;
    const canOverflowX = isScrollableOverflow(style.overflowX) && maxLeft > 1;

    const effTop = canOverflowY ? getEffectiveTargetTop(el) : 0;
    const effLeft = canOverflowX ? getEffectiveTargetLeft(el) : 0;

    const canMoveY =
      canOverflowY &&
      ((dy > 0 && effTop < maxTop - 0.5) || (dy < 0 && effTop > 0.5));
    const canMoveX =
      canOverflowX &&
      ((dx > 0 && effLeft < maxLeft - 0.5) || (dx < 0 && effLeft > 0.5));

    if (canMoveY || canMoveX) {
      return { el, scrollX: canMoveX, scrollY: canMoveY };
    }

    // Respect overscroll-behavior: contain / none so modal bounds don't leak scroll
    if (
      (dy !== 0 &&
        canOverflowY &&
        (style.overscrollBehaviorY === 'contain' || style.overscrollBehaviorY === 'none')) ||
      (dx !== 0 &&
        canOverflowX &&
        (style.overscrollBehaviorX === 'contain' || style.overscrollBehaviorX === 'none'))
    ) {
      return null;
    }

    el = el.parentElement;
  }

  return null;
}

function normalizeWheelDelta(raw: number, mode: number, pageSize: number): number {
  if (raw === 0) return 0;
  if (mode === WheelEvent.DOM_DELTA_LINE) {
    return raw * 36;
  }
  if (mode === WheelEvent.DOM_DELTA_PAGE) {
    return raw * pageSize * 0.85;
  }
  return raw;
}

function setScrollBlur(el: HTMLElement, state: ScrollAnimState, active: boolean) {
  if (state.isBlurring === active) return;
  state.isBlurring = active;
  if (active) {
    el.setAttribute('data-scroll-blur', 'active');
  } else {
    el.removeAttribute('data-scroll-blur');
  }
}

function startTick(el: HTMLElement, state: ScrollAnimState) {
  if (state.rafId !== null) return;
  state.lastTs = performance.now();

  const step = () => {
    if (!el.isConnected) {
      state.isBlurring = false;
      state.rafId = null;
      return;
    }

    // Yield immediately if programmatic scroll (e.g. chat scrollToBottom) or thumb drag occurred
    if (
      Math.abs(el.scrollTop - state.lastWrittenTop) > 4 ||
      Math.abs(el.scrollLeft - state.lastWrittenLeft) > 4
    ) {
      setScrollBlur(el, state, false);
      state.currentTop = el.scrollTop;
      state.targetTop = el.scrollTop;
      state.lastWrittenTop = el.scrollTop;
      state.currentLeft = el.scrollLeft;
      state.targetLeft = el.scrollLeft;
      state.lastWrittenLeft = el.scrollLeft;
      state.rafId = null;
      return;
    }

    const now = performance.now();
    const dt = Math.min(0.05, Math.max(0.001, (now - state.lastTs) / 1000));
    state.lastTs = now;

    const maxTop = Math.max(0, el.scrollHeight - el.clientHeight);
    const maxLeft = Math.max(0, el.scrollWidth - el.clientWidth);
    state.targetTop = clamp(state.targetTop, 0, maxTop);
    state.targetLeft = clamp(state.targetLeft, 0, maxLeft);

    const alpha = 1 - Math.exp(-state.speed * dt);
    const diffY = state.targetTop - state.currentTop;
    const diffX = state.targetLeft - state.currentLeft;
    const prevTop = state.currentTop;
    const prevLeft = state.currentLeft;

    let doneY = false;
    let doneX = false;

    if (Math.abs(diffY) < 0.25) {
      state.currentTop = state.targetTop;
      doneY = true;
    } else {
      state.currentTop += diffY * alpha;
    }

    if (Math.abs(diffX) < 0.25) {
      state.currentLeft = state.targetLeft;
      doneX = true;
    } else {
      state.currentLeft += diffX * alpha;
    }

    el.scrollTop = state.currentTop;
    el.scrollLeft = state.currentLeft;
    state.lastWrittenTop = el.scrollTop;
    state.lastWrittenLeft = el.scrollLeft;

    const movedPx = Math.hypot(state.currentTop - prevTop, state.currentLeft - prevLeft);
    const velocityPxPerSec = movedPx / dt;
    const remainingPx = Math.hypot(diffX, diffY);

    if (doneY && doneX) {
      setScrollBlur(el, state, false);
      state.rafId = null;
    } else {
      if (!state.isBlurring && velocityPxPerSec > 220 && remainingPx > 10) {
        setScrollBlur(el, state, true);
      } else if (state.isBlurring && velocityPxPerSec < 105) {
        setScrollBlur(el, state, false);
      }
      state.rafId = requestAnimationFrame(step);
    }
  };

  state.rafId = requestAnimationFrame(step);
}

export function initSmoothWheelScroll(): () => void {
  if (typeof window === 'undefined') return () => {};

  const handleWheel = (e: WheelEvent) => {
    if (e.defaultPrevented || e.ctrlKey || e.metaKey) return;
    if (document.documentElement.dataset.uiMode === 'hidden') return;

    let rawX = e.deltaX;
    let rawY = e.deltaY;
    if (e.shiftKey && rawX === 0 && rawY !== 0) {
      rawX = rawY;
      rawY = 0;
    }
    if (rawX === 0 && rawY === 0) return;

    const found = findScrollableContainer(e.target, rawX, rawY);
    if (!found) return;

    const { el, scrollX, scrollY } = found;
    e.preventDefault();

    const dy = scrollY ? normalizeWheelDelta(rawY, e.deltaMode, el.clientHeight) : 0;
    const dx = scrollX ? normalizeWheelDelta(rawX, e.deltaMode, el.clientWidth) : 0;

    // Mouse wheel notches send larger impulses (>= 24px or line mode): give silky gliding inertia
    const isNotchedWheel =
      e.deltaMode !== WheelEvent.DOM_DELTA_PIXEL ||
      Math.abs(dy) >= 24 ||
      Math.abs(dx) >= 24;

    const strideBoost = isNotchedWheel ? 1.25 : 1.05;
    const speed = isNotchedWheel ? 7.2 : 12.0;

    const maxTop = Math.max(0, el.scrollHeight - el.clientHeight);
    const maxLeft = Math.max(0, el.scrollWidth - el.clientWidth);

    let state = scrollStates.get(el);
    if (!state) {
      state = {
        currentTop: el.scrollTop,
        targetTop: el.scrollTop,
        currentLeft: el.scrollLeft,
        targetLeft: el.scrollLeft,
        lastWrittenTop: el.scrollTop,
        lastWrittenLeft: el.scrollLeft,
        lastTs: performance.now(),
        speed,
        isBlurring: false,
        rafId: null,
      };
      scrollStates.set(el, state);
    } else if (
      state.rafId === null ||
      Math.abs(el.scrollTop - state.lastWrittenTop) > 4 ||
      Math.abs(el.scrollLeft - state.lastWrittenLeft) > 4
    ) {
      state.currentTop = el.scrollTop;
      state.targetTop = el.scrollTop;
      state.lastWrittenTop = el.scrollTop;
      state.currentLeft = el.scrollLeft;
      state.targetLeft = el.scrollLeft;
      state.lastWrittenLeft = el.scrollLeft;
    }

    state.speed = speed;
    if (scrollY) {
      state.targetTop = clamp(state.targetTop + dy * strideBoost, 0, maxTop);
    }
    if (scrollX) {
      state.targetLeft = clamp(state.targetLeft + dx * strideBoost, 0, maxLeft);
    }

    startTick(el, state);
  };

  document.addEventListener('wheel', handleWheel, { passive: false, capture: true });
  return () => {
    document.removeEventListener('wheel', handleWheel, { capture: true });
  };
}
