/** 88 ngôn ngữ Microsoft liệt kê cho Windows 11 (gói ngôn ngữ và LIP), tên viết bằng chính ngôn ngữ đó. */
export const LANGS = [
  ["af", "Afrikaans"], ["sq", "Shqip"], ["am", "አማርኛ"], ["ar", "العربية"], ["hy", "Հայերեն"], ["as", "অসমীয়া"],
  ["az", "Azərbaycanca"], ["bn", "বাংলা"], ["eu", "Euskara"], ["be", "Беларуская"], ["bs", "Bosanski"], ["bg", "Български"],
  ["ca", "Català"], ["ca-valencia", "Valencià"], ["chr", "ᏣᎳᎩ"], ["cs", "Čeština"], ["cy", "Cymraeg"], ["da", "Dansk"],
  ["de", "Deutsch"], ["et", "Eesti"], ["el", "Ελληνικά"], ["en", "English (United States)"], ["en-GB", "English (United Kingdom)"],
  ["es", "Español (España)"], ["es-MX", "Español (México)"], ["fil", "Filipino"], ["fr", "Français (France)"], ["fr-CA", "Français (Canada)"],
  ["ga", "Gaeilge"], ["gd", "Gàidhlig"], ["gl", "Galego"], ["ka", "ქართული"], ["gu", "ગુજરાતી"], ["he", "עברית"],
  ["hi", "हिन्दी"], ["hr", "Hrvatski"], ["hu", "Magyar"], ["id", "Bahasa Indonesia"], ["is", "Íslenska"], ["it", "Italiano"],
  ["ja", "日本語"], ["kn", "ಕನ್ನಡ"], ["kk", "Қазақ тілі"], ["km", "ខ្មែរ"], ["ko", "한국어"], ["kok", "कोंकणी"],
  ["lo", "ລາວ"], ["lv", "Latviešu"], ["lb", "Lëtzebuergesch"], ["lt", "Lietuvių"], ["mk", "Македонски"], ["ms", "Bahasa Melayu"],
  ["ml", "മലയാളം"], ["mt", "Malti"], ["mi", "Te reo Māori"], ["mr", "मराठी"], ["nb", "Norsk bokmål"], ["nn", "Norsk nynorsk"],
  ["ne", "नेपाली"], ["nl", "Nederlands"], ["or", "ଓଡ଼ିଆ"], ["fa", "فارسی"], ["pl", "Polski"], ["pt-BR", "Português (Brasil)"],
  ["pt-PT", "Português (Portugal)"], ["pa", "ਪੰਜਾਬੀ"], ["quz", "Runasimi"], ["ro", "Română"], ["ru", "Русский"], ["sr-Cyrl", "Српски (ћирилица)"],
  ["sr-Cyrl-BA", "Српски (Босна и Херцеговина)"], ["sr-Latn", "Srpski (latinica)"], ["sk", "Slovenčina"], ["sl", "Slovenščina"], ["fi", "Suomi"], ["sv", "Svenska"],
  ["ta", "தமிழ்"], ["tt", "Татар"], ["te", "తెలుగు"], ["th", "ไทย"], ["tr", "Türkçe"], ["uk", "Українська"],
  ["ur", "اردو"], ["ug", "ئۇيغۇرچە"], ["uz", "Oʻzbekcha"], ["vi", "Tiếng Việt"], ["zh-CN", "简体中文"], ["zh-TW", "繁體中文"],
] as const satisfies readonly (readonly [string, string])[];

export type Lang = (typeof LANGS)[number][0];

/** Biến thể vùng chỉ ghi các câu khác với ngôn ngữ gốc. */
export const BASE: Partial<Record<Lang, Lang>> = { "ca-valencia": "ca", "es-MX": "es", "fr-CA": "fr", "sr-Cyrl-BA": "sr-Cyrl" };

/**
 * WebView2 không có (hoặc chỉ có một phần) cách viết ngày và số của các ngôn ngữ này, nên mượn của ngôn ngữ viết giống.
 * Nếu không, ngày hiện theo kiểu Mỹ, tháng trước ngày.
 */
export const FORMAT_LIKE: Partial<Record<Lang, string>> = {
  az: "de", bs: "de", is: "de", mk: "de",
  be: "ru", ka: "ru", kk: "ru", tt: "ru",
  gl: "pt-BR", lo: "pt-BR",
  cy: "en-GB", ga: "en-GB", gd: "en-GB", km: "en-GB", mi: "en-GB", mt: "en-GB",
  as: "en-IN", kok: "en-IN", pa: "en-IN",
};

export const RTL: ReadonlySet<Lang> = new Set<Lang>(["ar", "he", "fa", "ur", "ug"]);

/** Vùng không có bản riêng thì dùng bản này: Tây Ban Nha ngữ ở châu Mỹ gần Mexico hơn, tiếng Anh ngoài Mỹ gần Anh hơn. */
const ELSEWHERE: Partial<Record<string, Lang>> = { en: "en-GB", es: "es-MX", pt: "pt-PT" };

/** Đủ ngôn ngữ, chữ viết và vùng; mã cũ được đổi sang mã mới (`iw` thành `he`). */
function full(tag: string) {
  const at = new Intl.Locale(tag.replace(/^no\b/, "nb")).maximize();
  return { language: at.language, script: at.script, place: `${at.region}${/-valencia\b/.test(at.toString()) ? "-valencia" : ""}` };
}
const KNOWN = LANGS.map(([code]) => ({ code, ...full(code) }));

/** Bản dịch hợp nhất với các ngôn ngữ người dùng chọn trong Windows, theo thứ tự ưu tiên. `ready`: ngôn ngữ đã có bản dịch. */
export function matchLang(wanted: readonly string[], ready: (code: Lang) => boolean = () => true): Lang {
  for (const tag of wanted) {
    let at;
    try {
      at = full(tag);
    } catch {
      continue; // mã lạ: thử ngôn ngữ kế tiếp
    }
    // Cùng tiếng khác chữ viết thì người dùng có thể không đọc được: không tính là khớp.
    const near = KNOWN.filter((k) => k.language === at.language && k.script === at.script && ready(k.code));
    const elsewhere = ELSEWHERE[at.language];
    if (near.length) return (near.find((k) => k.place === at.place) ?? near.find((k) => k.code === elsewhere) ?? near[0]).code;
  }
  return "en";
}
