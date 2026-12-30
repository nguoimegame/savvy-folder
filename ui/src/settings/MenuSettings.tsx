import { msg, t } from "../i18n";
import { BLANK_COMMANDS, ITEM_COMMANDS, type MenuCommand } from "../menu/commands";
import { Group, Switch } from "./parts";

const GROUPS = [
  { title: msg("File và thư mục"), commands: ITEM_COMMANDS },
  { title: msg("Vùng trống trong thư mục"), commands: BLANK_COMMANDS },
];

/** Choose which commands appear in the context menu. */
export function MenuSettings({ hidden, onChange }: { hidden: MenuCommand[]; onChange(hidden: MenuCommand[]): void }) {
  return (
    <>
      <div className="set-intro">
        <p className="mute">
          {t("Tắt những lệnh bạn không dùng để menu gọn hơn. “Menu Windows đầy đủ…” luôn hiện. Phím tắt của lệnh đã ẩn vẫn chạy.")}
        </p>
        <button type="button" className="secondary" disabled={!hidden.length} onClick={() => onChange([])}>
          {t("Hiện lại tất cả")}
        </button>
      </div>
      <div className="set-columns">
        {GROUPS.map(({ title, commands }) => (
          <Group key={title} title={t(title)}>
            {commands.map(({ id, label }) => (
              <Switch
                key={id}
                title={label}
                checked={!hidden.includes(id)}
                onChange={(on) => onChange(on ? hidden.filter((h) => h !== id) : [...hidden, id])}
              />
            ))}
          </Group>
        ))}
      </div>
    </>
  );
}
