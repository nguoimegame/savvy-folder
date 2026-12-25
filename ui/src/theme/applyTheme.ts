import type { Theme } from "../ipc";

export function applyTheme(root: HTMLElement, theme: Theme): void {
  for (const [token, value] of Object.entries(theme.tokens)) root.style.setProperty(`--${token}`, value);
  root.style.colorScheme = theme.appearance;
}
