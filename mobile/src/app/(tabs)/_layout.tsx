// Bottom tabs (spec §3 screens): Bolo (home), Khata (ledger), Udhaar, Stock, Hisaab (dashboard).
import { Tabs } from 'expo-router';
import { type ColorValue, Text } from 'react-native';

import { useLang } from '@/i18n/LanguageProvider';
import { colors } from '@/theme';

const icon = (glyph: string) => ({ color }: { color: ColorValue }) => <Text style={{ fontSize: 20, color }}>{glyph}</Text>;

export default function TabsLayout() {
  const { w } = useLang();
  return (
    <Tabs
      screenOptions={{
        headerShown: false,
        tabBarActiveTintColor: colors.primary,
        tabBarInactiveTintColor: colors.muted,
        tabBarStyle: { backgroundColor: colors.card, height: 64, paddingBottom: 8 },
        tabBarLabelStyle: { fontSize: 13, fontWeight: '700' },
      }}>
      <Tabs.Screen name="index" options={{ title: w('Bolo'), tabBarIcon: icon('🎤') }} />
      <Tabs.Screen name="khata" options={{ title: w('Khata'), tabBarIcon: icon('📒') }} />
      <Tabs.Screen name="udhaar" options={{ title: w('Udhaar'), tabBarIcon: icon('🧾') }} />
      <Tabs.Screen name="stock" options={{ title: w('Stock'), tabBarIcon: icon('📦') }} />
      <Tabs.Screen name="dashboard" options={{ title: w('Hisaab'), tabBarIcon: icon('📊') }} />
    </Tabs>
  );
}
