// The app language for code outside React (voice, alerts). Set by LanguageProvider.
import type { Lang } from './langs';

let current: Lang = 'en';

export const getLang = (): Lang => current;
export const setCurrentLang = (l: Lang): void => {
  current = l;
};
