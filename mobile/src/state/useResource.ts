// Load data for a screen, with refresh and a readable error. Refreshes when the screen is focused.
import { useFocusEffect } from 'expo-router';
import { useCallback, useState } from 'react';

import { getLang } from '@/i18n/current';
import { message } from '@/i18n/translate';
import { ApiError, OfflineError } from '@/api/client';

export function useResource<T>(load: () => Promise<T>, deps: unknown[] = []) {
  const [data, setData] = useState<T | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      setData(await load());
      setError(null);
    } catch (e) {
      setError(e instanceof OfflineError ? 'Internet / server se jud nahi paaye.' : e instanceof ApiError ? message(e.spoken, getLang()) : String(e));
    } finally {
      setLoading(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, deps);

  useFocusEffect(
    useCallback(() => {
      void refresh();
    }, [refresh]),
  );

  return { data, error, loading, refresh };
}
