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

export type Lang = 'en' | 'de' | 'es' | 'fr' | 'it' | 'nl' | 'pt';

const DICTS: Record<Lang, Record<I18nKey, string>> = {
  en,
  de,
  es,
  fr,
  it,
  nl,
  pt,
};

export const LANGUAGE_NAMES: Record<Lang, string> = {
  en: 'English',
  de: 'Deutsch',
  es: 'Español',
  fr: 'Français',
  it: 'Italiano',
  nl: 'Nederlands',
  pt: 'Português',
};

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
