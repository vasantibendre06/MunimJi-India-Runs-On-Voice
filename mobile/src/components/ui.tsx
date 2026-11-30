// Basic building blocks: screen container, card, text, buttons, period switch, empty/error states.
import { Children, type ReactNode } from 'react';
import { ActivityIndicator, KeyboardAvoidingView, Platform, Pressable, RefreshControl, ScrollView, StyleSheet, Text, View, type ViewStyle } from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';

import type { Period } from '@/api/types';
import { useLang } from '@/i18n/LanguageProvider';
import { colors, font, radius, space } from '@/theme';

/** Scrollable page. When the keyboard opens, the page shrinks above it and stays scrollable, so the
 *  field being typed in (and the buttons below it) can always be reached. */
export function Screen({ children, refreshing, onRefresh }: { children: ReactNode; refreshing?: boolean; onRefresh?: () => void }) {
  return (
    <SafeAreaView style={styles.safe} edges={['top']}>
      <KeyboardAvoidingView style={styles.safe} behavior={Platform.OS === 'ios' ? 'padding' : 'height'}>
        <ScrollView
          contentContainerStyle={styles.scroll}
          keyboardShouldPersistTaps="handled"
          keyboardDismissMode="on-drag"
          automaticallyAdjustKeyboardInsets
          refreshControl={onRefresh ? <RefreshControl refreshing={!!refreshing} onRefresh={onRefresh} /> : undefined}>
          {children}
        </ScrollView>
      </KeyboardAvoidingView>
    </SafeAreaView>
  );
}

export function Card({ children, style, tone }: { children: ReactNode; style?: ViewStyle; tone?: 'ok' | 'warn' | 'danger' }) {
  const bg = tone === 'ok' ? colors.okBg : tone === 'warn' ? colors.warnBg : tone === 'danger' ? colors.dangerBg : colors.card;
  return <View style={[styles.card, { backgroundColor: bg }, style]}>{children}</View>;
}

/** Text children shown in the app language (see i18n/LanguageProvider). */
function useScripted(children: ReactNode): ReactNode {
  const { w, lang } = useLang();
  if (lang === 'hinglish') return children;
  // Several string pieces ("Bikri ", "₹500") are joined first so whole phrases are translated.
  const parts = Children.toArray(children);
  if (parts.every((c) => typeof c === 'string' || typeof c === 'number')) return w(parts.join(''));
  return Children.map(children, (c) => (typeof c === 'string' ? w(c) : c));
}

export function Title({ children }: { children: ReactNode }) {
  return <Text style={styles.title}>{useScripted(children)}</Text>;
}

export function Label({ children, muted, bold, size = 'body' }: { children: ReactNode; muted?: boolean; bold?: boolean; size?: keyof typeof font }) {
  return <Text style={{ fontSize: font[size], color: muted ? colors.muted : colors.text, fontWeight: bold ? '700' : '400' }}>{useScripted(children)}</Text>;
}

/** Plain text in the app's script (for places that style their own <Text>). */
export function T({ children, style }: { children: ReactNode; style?: import('react-native').StyleProp<import('react-native').TextStyle> }) {
  return <Text style={style}>{useScripted(children)}</Text>;
}

export function Button({ label, onPress, kind = 'primary', disabled, big }: {
  label: string; onPress: () => void; kind?: 'primary' | 'ok' | 'danger' | 'ghost'; disabled?: boolean; big?: boolean;
}) {
  const { w } = useLang();
  const bg = { primary: colors.primary, ok: colors.ok, danger: colors.danger, ghost: 'transparent' }[kind];
  const fg = kind === 'ghost' ? colors.primary : colors.primaryText;
  return (
    <Pressable
      accessibilityRole="button"
      disabled={disabled}
      onPress={onPress}
      style={({ pressed }) => [styles.button, big && styles.buttonBig, { backgroundColor: bg, opacity: disabled ? 0.4 : pressed ? 0.75 : 1 }, kind === 'ghost' && styles.ghost]}>
      <Text style={{ color: fg, fontSize: big ? font.large : font.body, fontWeight: '700' }}>{w(label)}</Text>
    </Pressable>
  );
}

export function Row({ children, gap = space.sm }: { children: ReactNode; gap?: number }) {
  return <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap, alignItems: 'center' }}>{children}</View>;
}

const PERIODS: { value: Period; label: string }[] = [
  { value: 'today', label: 'Aaj' },
  { value: 'week', label: 'Hafta' },
  { value: 'month', label: 'Mahina' },
];

export function PeriodSwitch({ value, onChange }: { value: Period; onChange: (p: Period) => void }) {
  return (
    <View style={styles.segment}>
      {PERIODS.map((p) => (
        <Pressable key={p.value} onPress={() => onChange(p.value)} style={[styles.segmentItem, value === p.value && styles.segmentActive]}>
          <T style={{ fontSize: font.body, fontWeight: '700', color: value === p.value ? colors.primaryText : colors.text }}>{p.label}</T>
        </Pressable>
      ))}
    </View>
  );
}

export function Loading() {
  return <ActivityIndicator style={{ marginTop: space.xl }} color={colors.primary} size="large" />;
}

export function ErrorNote({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <Card tone="danger">
      <Label>{message}</Label>
      {onRetry ? <Button kind="ghost" label="Dobara koshish" onPress={onRetry} /> : null}
    </Card>
  );
}

const styles = StyleSheet.create({
  safe: { flex: 1, backgroundColor: colors.bg },
  scroll: { padding: space.lg, gap: space.md, paddingBottom: space.xxl * 2 },
  card: { borderRadius: radius.md, padding: space.lg, gap: space.sm, borderWidth: 1, borderColor: colors.border },
  title: { fontSize: font.title, fontWeight: '800', color: colors.text },
  button: { paddingVertical: space.md, paddingHorizontal: space.lg, borderRadius: radius.md, alignItems: 'center', justifyContent: 'center', minHeight: 48 },
  buttonBig: { minHeight: 60, paddingHorizontal: space.xl, flexGrow: 1 },
  ghost: { borderWidth: 1, borderColor: colors.primary },
  segment: { flexDirection: 'row', backgroundColor: colors.card, borderRadius: radius.pill, borderWidth: 1, borderColor: colors.border, padding: 4 },
  segmentItem: { flex: 1, paddingVertical: space.sm, borderRadius: radius.pill, alignItems: 'center' },
  segmentActive: { backgroundColor: colors.primary },
});
