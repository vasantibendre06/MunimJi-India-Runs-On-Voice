// Root navigator + sign-in gate.
//   signed out           → /login
//   signed in, no profile → /profile-setup
//   otherwise            → the app (tabs, bill, reminders, settings, rates…)
// Signing out (or the server ending the session) returns to /login from anywhere.
import { router, Stack, useSegments } from 'expo-router';
import * as SplashScreen from 'expo-splash-screen';
import { useEffect, useState } from 'react';

import { api } from '@/api/endpoints';
import { loadSession, onSessionChange } from '@/auth/session';
import { LanguageProvider, useLang } from '@/i18n/LanguageProvider';
import { colors } from '@/theme';

SplashScreen.preventAutoHideAsync();

const PUBLIC = new Set(['login']);

function Gate() {
  const segments = useSegments();
  const [ready, setReady] = useState(false);
  const { w } = useLang();

  useEffect(() => {
    let alive = true;
    void (async () => {
      const s = await loadSession();
      if (!alive) return;
      if (!s) {
        router.replace('/login');
      } else {
        const me = await api.me().catch(() => null);
        if (me && !me.profile) router.replace('/profile-setup');
      }
      setReady(true);
      void SplashScreen.hideAsync();
    })();
    const off = onSessionChange((s) => {
      if (!s) router.replace('/login');
    });
    return () => {
      alive = false;
      off();
    };
  }, []);

  // Deep links / back button can't reach the app while signed out.
  useEffect(() => {
    if (!ready) return;
    void loadSession().then((s) => {
      if (!s && !PUBLIC.has(segments[0] ?? '')) router.replace('/login');
    });
  }, [ready, segments]);

  return (
    <Stack screenOptions={{ headerStyle: { backgroundColor: colors.bg }, headerTintColor: colors.text, contentStyle: { backgroundColor: colors.bg } }}>
      <Stack.Screen name="(tabs)" options={{ headerShown: false }} />
      <Stack.Screen name="login" options={{ headerShown: false, gestureEnabled: false }} />
      <Stack.Screen name="profile-setup" options={{ title: w('Dukaan ki jaankari'), headerBackVisible: false }} />
      <Stack.Screen name="signout" options={{ title: 'Sign out' }} />
      <Stack.Screen name="bill/[no]" options={{ title: w('Bill') }} />
      <Stack.Screen name="reminders" options={{ title: w('Yaad dilana') }} />
      <Stack.Screen name="settings" options={{ title: w('Settings') }} />
      <Stack.Screen name="rates-today" options={{ title: w('Aaj ke rate'), headerBackVisible: false, gestureEnabled: false }} />
    </Stack>
  );
}

export default function RootLayout() {
  return (
    <LanguageProvider>
      <Gate />
    </LanguageProvider>
  );
}
