// The app language (English / हिंदी / Hinglish), chosen at sign-in and in Settings, saved on the phone.
//   w(text)            the app's own text in that language
//   tx(message)        a backend message in that language
//   item(name, nameHi) an item name in that language
import AsyncStorage from '@react-native-async-storage/async-storage';
import { createContext, type ReactNode, useCallback, useContext, useEffect, useMemo, useState } from 'react';

import type { Spoken } from '@/api/types';
import { setCurrentLang } from './current';
import type { Lang } from './langs';
import { itemName, message, translate } from './translate';

const KEY = 'munimji.lang.v1';

interface LangApi {
  lang: Lang;
  setLang: (l: Lang) => Promise<void>;
  w: (text: string) => string;
  tx: (m: (Pick<Spoken, 'show' | 'say'> & { en?: string | null }) | null | undefined) => string;
  item: (name: string, nameHi?: string | null) => string;
}

const Ctx = createContext<LangApi>({
  lang: 'en',
  setLang: async () => undefined,
  w: (t) => translate(t, 'en'),
  tx: (m) => message(m, 'en'),
  item: (n) => itemName(n, null, 'en'),
});

export function LanguageProvider({ children }: { children: ReactNode }) {
  const [lang, set] = useState<Lang>('en');
  useEffect(() => {
    void AsyncStorage.getItem(KEY).then((s) => {
      if (s === 'en' || s === 'hi' || s === 'hinglish') {
        set(s);
        setCurrentLang(s);
      }
    }).catch(() => undefined);
  }, []);
  const setLang = useCallback(async (l: Lang) => {
    set(l);
    setCurrentLang(l);
    await AsyncStorage.setItem(KEY, l).catch(() => undefined);
  }, []);
  const api = useMemo<LangApi>(() => ({
    lang,
    setLang,
    w: (t) => translate(t, lang),
    tx: (m) => message(m, lang),
    item: (n, hi) => itemName(n, hi, lang),
  }), [lang, setLang]);
  return <Ctx.Provider value={api}>{children}</Ctx.Provider>;
}

export const useLang = () => useContext(Ctx);
