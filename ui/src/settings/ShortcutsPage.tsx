import { t } from "../i18n";
import { ACTIONS, combo, type Keys } from "../nav/hotkeys";
import { Group, Line } from "./parts";

/** Click a box and press a new key combination. Arrow, copy, paste, and delete keys follow Windows. */
export function ShortcutsPage({ keys, onChange }: { keys: Keys; onChange(keys: Keys): void }) {
  return (
    <Group title={t("Phím tắt")} note={t("Bấm vào ô rồi nhấn tổ hợp có Ctrl, Alt, hoặc phím F.")}>
      {ACTIONS.map(([id, title, standard]) => {
        const now = keys[id] ?? standard;
        const taken = ACTIONS.find(([other, , key]) => other !== id && (keys[other] ?? key) === now);
        return (
          <Line key={id} title={title} note={taken && t("Trùng với “{0}”.", taken[1])}>
            <button
              type="button"
              className="secondary"
              aria-label={t("Phím của {0}: {1}", title, now)}
              onKeyDown={(e) => {
                const next = combo(e);
                if (!next) return;
                e.preventDefault();
                onChange({ ...keys, [id]: next });
              }}
            >
              {now}
            </button>
            {now !== standard && (
              <button type="button" className="secondary" aria-label={t("Trả phím mặc định cho {0}", title)} onClick={() => onChange({ ...keys, [id]: standard })}>
                ↺
              </button>
            )}
          </Line>
        );
      })}
    </Group>
  );
}
