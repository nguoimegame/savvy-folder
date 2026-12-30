import { useState } from "react";
import { t } from "../i18n";
import type { Command } from "./Menu";

/** Compare text ignoring case and Vietnamese diacritics. */
export const fold = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/gi, "d").toLowerCase();

/** Type a name to run a command. Every word typed must appear in the command name, in any order. */
export function Palette({ commands, onClose }: { commands: Command[]; onClose(): void }) {
  const [text, setText] = useState("");
  const [at, setAt] = useState(0);
  const words = fold(text).split(" ").filter(Boolean);
  const found = commands.filter((c) => !c.disabled && words.every((w) => fold(c.label).includes(w)));
  const cursor = Math.min(at, Math.max(0, found.length - 1));
  const run = (command?: Command) => {
    if (!command) return;
    onClose();
    command.run?.();
  };
  return (
    <div className="confirm palette" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div role="dialog" aria-label={t("Bảng lệnh")}>
        <input
          autoFocus
          role="combobox"
          aria-expanded="true"
          aria-controls="palette-list"
          aria-activedescendant={found.length ? `palette-${cursor}` : undefined}
          placeholder={t("Gõ tên lệnh…")}
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            if (e.key === "Escape") onClose();
            else if (e.key === "Enter") run(found[cursor]);
            else if (e.key === "ArrowDown") setAt(Math.min(found.length - 1, cursor + 1));
            else if (e.key === "ArrowUp") setAt(Math.max(0, cursor - 1));
            else return;
            e.preventDefault();
            e.stopPropagation();
          }}
        />
        <ul id="palette-list" role="listbox" aria-label={t("Lệnh")}>
          {found.map((command, i) => (
            <li
              key={command.label}
              id={`palette-${i}`}
              role="option"
              aria-selected={i === cursor}
              ref={(el) => void (i === cursor && el?.scrollIntoView?.({ block: "nearest" }))}
              onMouseMove={() => setAt(i)}
              onClick={() => run(command)}
            >
              <span>{command.label}</span>
              {command.keys && <kbd>{command.keys}</kbd>}
            </li>
          ))}
        </ul>
        {!found.length && <p className="mute">{t("Không có lệnh nào khớp")}</p>}
      </div>
    </div>
  );
}
