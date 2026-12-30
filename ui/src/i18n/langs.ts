/**
 * The 88 languages Microsoft lists for Windows 11 (language packs and LIPs), each named in its
 * own language.
 */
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

/** Regional variants only list strings that differ from the base language. */
export const BASE: Partial<Record<Lang, Lang>> = { "ca-valencia": "ca", "es-MX": "es", "fr-CA": "fr", "sr-Cyrl-BA": "sr-Cyrl" };

/**
 * WebView2 lacks (or only partially has) date and number formatting for these languages, so borrow
 * from a language that writes them similarly. Otherwise dates render in US format (month before day).
 */
export const FORMAT_LIKE: Partial<Record<Lang, string>> = {
  az: "de", bs: "de", is: "de", mk: "de",
  be: "ru", ka: "ru", kk: "ru", tt: "ru",
  gl: "pt-BR", lo: "pt-BR",
  cy: "en-GB", ga: "en-GB", gd: "en-GB", km: "en-GB", mi: "en-GB", mt: "en-GB",
  as: "en-IN", kok: "en-IN", pa: "en-IN",
};

export const RTL: ReadonlySet<Lang> = new Set<Lang>(["ar", "he", "fa", "ur", "ug"]);

/**
 * Fallback for regions without their own locale: Latin American Spanish is closer to Mexico, and
 * non-US English is closer to the UK.
 */
const ELSEWHERE: Partial<Record<string, Lang>> = { en: "en-GB", es: "es-MX", pt: "pt-PT" };

/** Full language, script, and region; legacy tags are normalized (`iw` to `he`). */
function full(tag: string) {
  const at = new Intl.Locale(tag.replace(/^no\b/, "nb")).maximize();
  return { language: at.language, script: at.script, place: `${at.region}${/-valencia\b/.test(at.toString()) ? "-valencia" : ""}` };
}
const KNOWN = LANGS.map(([code]) => ({ code, ...full(code) }));

/**
 * Best matching translation for the user's Windows language list, in priority order. `ready`:
 * languages with translations.
 */
export function matchLang(wanted: readonly string[], ready: (code: Lang) => boolean = () => true): Lang {
  for (const tag of wanted) {
    let at;
    try {
      at = full(tag);
    } catch {
      continue; // unknown tag: try the next language
    }
    // Same language in a different script may be unreadable to the user: do not treat as a match.
    const near = KNOWN.filter((k) => k.language === at.language && k.script === at.script && ready(k.code));
    const elsewhere = ELSEWHERE[at.language];
    if (near.length) return (near.find((k) => k.place === at.place) ?? near.find((k) => k.code === elsewhere) ?? near[0]).code;
  }
  return "en";
}
