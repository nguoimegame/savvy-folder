import { useState } from "react";
import { t, tm } from "../i18n";
import type { Habit, Ipc, SfeError } from "../ipc";
import { useLoaded } from "../lib/hooks";
import { Dialog, Pending } from "./Dialog";

const lastPart = (path: string) => path.split("\\").filter(Boolean).at(-1) ?? path;

function HabitForm({ habit, busy, onAccept, onDecline }: { habit: Habit; busy: boolean; onAccept(name: string, nameHas: string): void; onDecline(): void }) {
  const kinds = habit.exts.map((ext) => ext.toUpperCase()).join(", ");
  const [name, setName] = useState(`${kinds} → ${lastPart(habit.dest)}`);
  const [nameHas, setNameHas] = useState("");
  return (
    <fieldset>
      <legend>{t("{0} đợt, {1} file {2} vào {3}", habit.times, habit.files, kinds, habit.dest)}</legend>
      <label className="set-line">
        <span>{t("Tên luật")}</span>
        <input value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      <label className="set-line">
        <span>{t("Chỉ khi tên file có chữ")}</span>
        <input value={nameHas} placeholder={t("Để trống: mọi file loại này")} onChange={(e) => setNameHas(e.target.value)} />
      </label>
      <div className="actions">
        <button type="button" className="primary" disabled={busy || !name.trim()} onClick={() => onAccept(name, nameHas)}>
          {t("Tạo luật")}
        </button>
        <button type="button" className="secondary" disabled={busy} onClick={onDecline}>
          {t("Đừng gợi ý nữa")}
        </button>
      </div>
    </fieldset>
  );
}

/** Repeated file moves, proposing new rules. The app never creates rules on its own. */
export function HabitsDialog({ ipc, session, onChange, onClose }: { ipc: Ipc; session: number; onChange(): void; onClose(): void }) {
  const [round, setRound] = useState(0);
  const found = useLoaded(() => ipc.ruleHabits(session), [ipc, session, round]);
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const run = (work: Promise<void>, done: string) => {
    setBusy(true);
    setMessage("");
    void work
      .then(
        () => {
          setMessage(done);
          setRound((n) => n + 1);
          onChange();
        },
        (e: SfeError) => setMessage(tm(e.message)),
      )
      .finally(() => setBusy(false));
  };
  return (
    <Dialog label={t("Gợi ý luật")} title={t("Bạn hay chuyển các file này")} close={t("Đóng")} actions={null} onClose={onClose}>
      <Pending of={found} text={t("Đang xem…")} />
      {found.value && !found.value.length && !message && <p className="mute">{t("Không còn gợi ý nào.")}</p>}
      {!!found.value?.length && (
        <div className="groups">
          {found.value.map((habit) => (
            <HabitForm
              key={`${habit.dest}|${habit.exts}`}
              habit={habit}
              busy={busy}
              onAccept={(name, nameHas) => run(ipc.acceptHabit(session, habit.exts, habit.dest, name, nameHas), t("Đã tạo luật. Xem hoặc xóa trong Cài đặt, trang Luật sắp xếp."))}
              onDecline={() => run(ipc.declineHabit(session, habit.exts, habit.dest), t("Sẽ không gợi ý việc này nữa."))}
            />
          ))}
        </div>
      )}
      {message && <p role="status">{message}</p>}
    </Dialog>
  );
}
