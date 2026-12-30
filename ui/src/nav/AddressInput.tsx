import { useRef, useState } from "react";
import { t } from "../i18n";
import type { Named } from "../ipc";
import { typed } from "./typed";

interface AddressInputProps {
  path: string;
  suggest(text: string): Promise<Named[]>;
  /** `isTyped`: text typed by the user; otherwise the real path of a suggestion. */
  onGo(text: string, isTyped: boolean): void;
  onClose(): void;
}

/** Address input: suggests past addresses when empty, subfolders while typing. */
export function AddressInput({ path, suggest, onGo, onClose }: AddressInputProps) {
  const [draft, setDraft] = useState(path);
  /** Folders matching the typed text; empty when nothing has been typed. */
  const [found, setFound] = useState<Named[]>();
  const [past] = useState(typed);
  const [at, setAt] = useState(-1);
  const asked = useRef(0);

  const options = found ? found.map((f) => ({ label: f.name, value: f.path })) : past.map((t) => ({ label: t, value: t }));
  const change = (text: string) => {
    setDraft(text);
    setAt(-1);
    const turn = ++asked.current;
    const show = (next: Named[]) => turn === asked.current && setFound(next);
    setFound((old) => old ?? []);
    suggest(text).then(show, () => show([]));
  };
  const go = (index: number) => {
    const option = options[index];
    // Past addresses are typed text and may still contain `%VAR%`; folder suggestions are real paths.
    if (option) onGo(option.value, !found);
    else if (draft.trim()) onGo(draft.trim(), true);
    else onClose();
  };

  return (
    <form
      className="address editing"
      onSubmit={(e) => {
        e.preventDefault();
        go(at);
      }}
    >
      <input
        aria-label={t("Đường dẫn")}
        aria-autocomplete="list"
        aria-controls="suggest"
        aria-activedescendant={at < 0 ? undefined : `suggest-${at}`}
        autoFocus
        onFocus={(e) => e.target.select()}
        value={draft}
        spellCheck={false}
        onChange={(e) => change(e.target.value)}
        onBlur={onClose}
        onKeyDown={(e) => {
          if (e.key === "Escape") return onClose();
          if (!options.length) return;
          const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
          if (step) {
            e.preventDefault();
            // -1 returns to the text being typed.
            setAt((now) => ((now + 1 + step + options.length + 1) % (options.length + 1)) - 1);
          } else if (e.key === "Tab" && !e.shiftKey && !e.ctrlKey) {
            e.preventDefault();
            const { value } = options[Math.max(at, 0)];
            change(found ? `${value.replace(/\\$/, "")}\\` : value);
          }
        }}
      />
      {options.length > 0 && (
        <ul
          id="suggest"
          className="suggest"
          role="listbox"
          aria-label={t("Gợi ý")}
          // Keep focus in the input so clicking an item or scrollbar doesn't close it.
          onMouseDown={(e) => e.preventDefault()}
        >
          {options.map((option, i) => (
            <li
              key={option.value}
              id={`suggest-${i}`}
              role="option"
              aria-selected={i === at}
              title={option.value}
              ref={i === at ? (item) => item?.scrollIntoView?.({ block: "nearest" }) : undefined}
              onClick={() => go(i)}
            >
              {option.label}
            </li>
          ))}
        </ul>
      )}
    </form>
  );
}
