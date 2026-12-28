/** Lựa chọn hiển thị chỉ giao diện dùng, nhớ qua lần mở sau. */
const KEY = "sfe.prefs";

export interface Prefs {
  hideExt: boolean;
  showSystem: boolean;
}

export function loadPrefs(): Prefs {
  let read: Partial<Prefs> = {};
  try {
    read = JSON.parse(localStorage.getItem(KEY) ?? "{}") ?? {};
  } catch {
    // chuỗi hỏng thì dùng mặc định
  }
  return { hideExt: read.hideExt === true, showSystem: read.showSystem === true };
}

export function savePrefs(prefs: Prefs) {
  try {
    localStorage.setItem(KEY, JSON.stringify(prefs));
  } catch {
    // đầy hoặc bị chặn: lần sau về mặc định
  }
}
