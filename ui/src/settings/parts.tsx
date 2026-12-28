import { type ReactNode, useId } from "react";

/** Một nhóm cài đặt có tên. */
export function Group({ title, note, children }: { title: string; note?: ReactNode; children: ReactNode }) {
  const id = useId();
  return (
    <section className="set-group" role="group" aria-labelledby={id}>
      <h4 id={id}>{title}</h4>
      {note && <p className="mute">{note}</p>}
      <div className="set-card">{children}</div>
    </section>
  );
}

/** Một dòng: tên và lời giải thích bên trái, nút bên phải. */
export function Line({ title, note, children }: { title: string; note?: ReactNode; children: ReactNode }) {
  return (
    <div className="set-line">
      <div>
        <span>{title}</span>
        {note && <small>{note}</small>}
      </div>
      {children}
    </div>
  );
}

/** Dòng bật tắt; bấm vào đâu trên dòng cũng được. */
export function Switch({ title, note, checked, onChange }: { title: string; note?: ReactNode; checked: boolean; onChange(on: boolean): void }) {
  const id = useId();
  return (
    <label className="set-line switch">
      <div>
        <span id={id}>{title}</span>
        {note && <small id={`${id}n`}>{note}</small>}
      </div>
      <input type="checkbox" aria-labelledby={id} aria-describedby={note ? `${id}n` : undefined} checked={checked} onChange={(e) => onChange(e.target.checked)} />
    </label>
  );
}
