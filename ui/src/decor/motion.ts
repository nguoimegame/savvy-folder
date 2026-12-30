/** Run a short animation unless Windows animations are disabled. */
export function play(el: Element | null | undefined, frames: Keyframe[], options: KeyframeAnimationOptions): void {
  if (!el?.animate || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  el.animate(frames, { easing: "cubic-bezier(0.16, 1, 0.3, 1)", ...options });
}

/** Ripple from the click point. Drawn via `::before` so no element is added to the React tree. */
export function ripple(e: PointerEvent): void {
  if (e.button !== 0) return;
  const button = (e.target as Element).closest?.<HTMLElement>(".tool, .place, .modes button, .primary, .secondary");
  if (!button || button.matches(":disabled")) return;
  const { left, top, width, height } = button.getBoundingClientRect();
  const [x, y] = [e.clientX - left, e.clientY - top];
  const reach = Math.hypot(Math.max(x, width - x), Math.max(y, height - y));
  button.style.setProperty("--ripple-at", `${x}px ${y}px`);
  play(
    button,
    [
      { "--ripple": "0px", opacity: 0.2 },
      { "--ripple": `${reach}px`, opacity: 0.14, offset: 0.6 },
      { "--ripple": `${reach}px`, opacity: 0 },
    ],
    { duration: 420, pseudoElement: "::before" },
  );
}
