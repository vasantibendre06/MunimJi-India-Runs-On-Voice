// The big mic button: tap to start, say "bas" / "ho gaya" / "that's it" (or tap again) to stop.
import { Pressable, StyleSheet, Text, View } from 'react-native';

import type { Phase } from '@/state/useVoiceFlow';
import { useLang } from '@/i18n/LanguageProvider';
import { colors, font, space } from '@/theme';

const LABELS: Record<Phase, string> = {
  idle: 'Mic dabaiye aur boliye',
  listening: 'Sun raha hoon… "bas" bolkar khatam kijiye',
  thinking: 'Samajh raha hoon…',
  ask: 'Mic dabakar jawab boliye',
  confirm: 'Mic dabakar haan / nahi boliye',
  correct: 'Mic dabakar sahi boliye',
  saving: 'Likh raha hoon…',
  done: 'Agla — mic dabaiye',
};

export function MicButton({ phase, listening, onPress, wakeWordOn }: {
  phase: Phase;
  listening: boolean;
  /** Tap: start listening; tap again while listening: stop. */
  onPress: () => void;
  wakeWordOn: boolean;
}) {
  const { w } = useLang();
  const busy = (phase === 'thinking' || phase === 'saving') && !listening;
  return (
    <View style={styles.wrap}>
      <Pressable
        accessibilityRole="button"
        accessibilityLabel="Mic"
        onPress={onPress}
        hitSlop={24}
        disabled={busy}
        style={({ pressed }) => [styles.mic, listening && styles.micLive, { opacity: busy ? 0.6 : pressed ? 0.85 : 1 }]}>
        <Text style={styles.icon}>{listening ? '●' : '🎤'}</Text>
      </Pressable>
      <Text style={styles.label}>{w(LABELS[phase])}</Text>
      <Text style={styles.hint}>{w(listening ? 'Khatam: "bas", "ho gaya", "that\'s it" — ya mic dobara dabaiye' : wakeWordOn ? 'Mic dabaiye ya "MunimJi" boliye' : 'Mic dabaiye, boliye, phir "bas" bolkar khatam kijiye')}</Text>
    </View>
  );
}

const SIZE = 148;
const styles = StyleSheet.create({
  wrap: { alignItems: 'center', gap: space.sm, paddingVertical: space.lg },
  mic: { width: SIZE, height: SIZE, borderRadius: SIZE / 2, backgroundColor: colors.primary, alignItems: 'center', justifyContent: 'center', elevation: 6 },
  micLive: { backgroundColor: colors.danger, transform: [{ scale: 1.06 }] },
  icon: { fontSize: 56, color: colors.primaryText },
  label: { fontSize: font.large, fontWeight: '800', color: colors.text },
  hint: { fontSize: font.small, color: colors.muted },
});
