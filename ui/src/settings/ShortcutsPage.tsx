import { ACTIONS, combo, type Keys } from "../nav/hotkeys";
import { Group, Line } from "./parts";

/** Bấm vào ô rồi nhấn tổ hợp mới. Phím mũi tên, sao chép, dán, xóa giữ theo Windows. */
export function ShortcutsPage({ keys, onChange }: { keys: Keys; onChange(keys: Keys): void }) {
  return (
    <Group title="Phím tắt" note="Bấm vào ô rồi nhấn tổ hợp có Ctrl, Alt, hoặc phím F.">
      {ACTIONS.map(([id, title, standard]) => {
        const now = keys[id] ?? standard;
        const taken = ACTIONS.find(([other, , key]) => other !== id && (keys[other] ?? key) === now);
        return (
          <Line key={id} title={title} note={taken && `Trùng với “${taken[1]}”.`}>
            <button
              type="button"
              className="secondary"
              aria-label={`Phím của ${title}: ${now}`}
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
              <button type="button" className="secondary" aria-label={`Trả phím mặc định cho ${title}`} onClick={() => onChange({ ...keys, [id]: standard })}>
                ↺
              </button>
            )}
          </Line>
        );
      })}
    </Group>
  );
}
