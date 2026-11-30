// Choose the app language. Used at sign-in and in Settings; changes apply immediately.
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { useLang } from '@/i18n/LanguageProvider';
import { LANGS } from '@/i18n/langs';
import { colors, font, radius, space } from '@/theme';

export function LanguagePicker() {
  const { lang, setLang } = useLang();
  return (
    <View style={styles.grid}>
      {LANGS.map((l) => {
        const active = l.id === lang;
        return (
          <Pressable key={l.id} onPress={() => void setLang(l.id)} style={[styles.chip, active && styles.active]} accessibilityState={{ selected: active }}>
            <Text style={[styles.label, active && styles.activeText]}>{l.label}</Text>
            <Text style={[styles.sample, active && styles.activeText]}>{l.sample}</Text>
          </Pressable>
        );
      })}
    </View>
  );
}

const styles = StyleSheet.create({
  grid: { flexDirection: 'row', flexWrap: 'wrap', gap: space.sm },
  chip: { paddingVertical: space.sm, paddingHorizontal: space.md, borderRadius: radius.md, borderWidth: 1, borderColor: colors.border, backgroundColor: colors.card, minWidth: 120 },
  active: { backgroundColor: colors.primary, borderColor: colors.primary },
  label: { fontSize: font.large, fontWeight: '700', color: colors.text },
  sample: { fontSize: font.small, color: colors.muted },
  activeText: { color: colors.primaryText },
});
