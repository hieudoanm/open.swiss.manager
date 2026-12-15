'use client';

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
  type FC,
  type ReactNode,
} from 'react';
import { en, type I18nKey } from './en';
export type { I18nKey } from './en';
import { de } from './de';
import { es } from './es';
import { fr } from './fr';
import { it } from './it';
import { nl } from './nl';
import { pt } from './pt';
import {
  af,
  ar,
  az,
  ca,
  ckb,
  cs,
  da,
  el,
  eu,
  fa,
  he,
  hr,
  hu,
  hy,
  id,
  kk,
  kmr,
  ky,
  lt,
  pl,
  ro,
  ru,
  sk,
  sl,
  sr,
  sv,
  tg,
  tk,
  tr,
  uk,
  uz,
  vi,
  zh,
} from './catalogue';

const DICTS = {
  en,
  de,
  es,
  fr,
  it,
  nl,
  pt,
  ar,
  hy,
  az,
  eu,
  ca,
  zh,
  hr,
  cs,
  da,
  el,
  he,
  hu,
  id,
  kmr,
  ckb,
  lt,
  fa,
  pl,
  ro,
  ru,
  sr,
  sk,
  sl,
  sv,
  tr,
  uk,
  vi,
  af,
  kk,
  ky,
  tg,
  tk,
  uz,
} satisfies Record<string, Record<I18nKey, string>>;

export type Lang = keyof typeof DICTS;

export const LANGUAGE_NAMES: Record<Lang, string> = {
  en: 'English',
  de: 'Deutsch',
  es: 'Español',
  fr: 'Français',
  it: 'Italiano',
  nl: 'Nederlands',
  pt: 'Português',
  ar: 'العربية',
  hy: 'Հայերեն',
  az: 'Azərbaycanca',
  eu: 'Euskara',
  ca: 'Català',
  zh: '中文',
  hr: 'Hrvatski',
  cs: 'Čeština',
  da: 'Dansk',
  el: 'Ελληνικά',
  he: 'עברית',
  hu: 'Magyar',
  id: 'Bahasa Indonesia',
  kmr: 'Kurdî (Kurmanjî)',
  ckb: 'کوردی (سۆرانی)',
  lt: 'Lietuvių',
  fa: 'فارسی',
  pl: 'Polski',
  ro: 'Română',
  ru: 'Русский',
  sr: 'Српски',
  sk: 'Slovenčina',
  sl: 'Slovenščina',
  sv: 'Svenska',
  tr: 'Türkçe',
  uk: 'Українська',
  vi: 'Tiếng Việt',
  af: 'Afrikaans',
  kk: 'Қазақша',
  ky: 'Кыргызча',
  tg: 'Тоҷикӣ',
  tk: 'Türkmençe',
  uz: 'O‘zbekcha',
};

const RTL_LANGS: ReadonlySet<Lang> = new Set(['ar', 'he', 'fa', 'ckb']);

export const isLang = (value: string): value is Lang =>
  Object.prototype.hasOwnProperty.call(LANGUAGE_NAMES, value);
const STORAGE_KEY = 'swiss-manager.lang';

interface I18nValue {
  lang: Lang;
  setLang: (l: Lang) => void;
  t: (key: I18nKey, vars?: Record<string, string>) => string;
}

const fallbackT = (key: I18nKey, vars?: Record<string, string>): string => {
  let str: string = en[key] ?? key;
  if (vars) {
    for (const [k, v] of Object.entries(vars)) {
      str = str.replaceAll(`{${k}}`, v);
    }
  }
  return str;
};

const I18nContext = createContext<I18nValue>({
  lang: 'en',
  setLang: () => undefined,
  t: fallbackT,
});

export const useI18n = (): I18nValue => useContext(I18nContext);

export const I18nProvider: FC<{ children: ReactNode }> = ({ children }) => {
  const [lang, setLangState] = useState<Lang>('en');

  useEffect(() => {
    const saved = localStorage.getItem(STORAGE_KEY);
    if (saved && isLang(saved)) setLangState(saved);
  }, []);

  useEffect(() => {
    document.documentElement.lang = lang;
    document.documentElement.dir = RTL_LANGS.has(lang) ? 'rtl' : 'ltr';
  }, [lang]);

  const setLang = useCallback((l: Lang) => {
    setLangState(l);
    localStorage.setItem(STORAGE_KEY, l);
  }, []);

  const t = useCallback(
    (key: I18nKey, vars?: Record<string, string>) => {
      let str = DICTS[lang][key] ?? en[key] ?? key;
      if (vars) {
        for (const [k, v] of Object.entries(vars)) {
          str = str.replaceAll(`{${k}}`, v);
        }
      }
      return str;
    },
    [lang]
  );

  return (
    <I18nContext.Provider value={{ lang, setLang, t }}>
      {children}
    </I18nContext.Provider>
  );
};
