// "Aaj ke rate" — shown on the first open of each day, before Home. Every item's price is filled in
// (yesterday's rate prefilled; change the ones that moved). Can't be skipped: Save works only when every
// item has a price, and back is blocked. Saving stores changes (with history) and confirms the rest.
import { router, Stack, useFocusEffect } from 'expo-router';
import { useCallback, useEffect, useState } from 'react';
import { BackHandler, StyleSheet, Text, TextInput, View } from 'react-native';

import { api } from '@/api/endpoints';
import type { RateRow } from '@/api/types';
import { Button, Card, Label, Loading, Screen } from '@/components/ui';
import { colors, font, space } from '@/theme';
import { useLang } from '@/i18n/LanguageProvider';
import { say } from '@/voice/tts';

const UNIT: Record<string, string> = { kg: 'kilo', g: 'gram', l: 'litre', ml: 'ml', pack: 'packet', pcs: 'piece', dozen: 'dozen' };
const parse = (v: string) => Number(v.replace(',', '.'));

export default function RatesToday() {
  const { w, item } = useLang();
  const [rows, setRows] = useState<RateRow[] | null>(null);
  const [values, setValues] = useState<Record<string, string>>({});
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void api.rates().then((card) => {
      setRows(card.items);
      setValues(Object.fromEntries(card.items.map((r) => [r.item, r.rate != null ? String(r.rate) : ''])));
    }).catch(() => setError('Server se jud nahi paaye. Internet dekhiye.'));
  }, []);

  // Not skippable: Android back does nothing here.
  useFocusEffect(useCallback(() => {
    const sub = BackHandler.addEventListener('hardwareBackPress', () => true);
    return () => sub.remove();
  }, []));

  const missing = rows?.filter((r) => !(parse(values[r.item] ?? '') > 0)) ?? [];
  const changed = rows?.filter((r) => parse(values[r.item] ?? '') !== r.rate).length ?? 0;

  const save = async () => {
    if (!rows || missing.length) return;
    setSaving(true);
    try {
      const res = await api.saveRates(rows.map((r) => ({ item: r.item, rate: parse(values[r.item]) })));
      router.back();
      void say(res.message);
    } catch {
      setError('Save nahi hua. Dobara koshish kijiye.');
      setSaving(false);
    }
  };

  return (
    <Screen>
      <Stack.Screen options={{ title: 'Aaj ke rate', headerBackVisible: false, gestureEnabled: false }} />
      <Card>
        <Label bold>Dukaan kholne se pehle aaj ke daam check kijiye</Label>
        <Label muted size="small">Kal ke daam bhare hain — jo badla hai wahi badliye. Har cheez ka daam zaroori hai.</Label>
      </Card>
      {error ? <Label>{error}</Label> : null}
      {!rows ? (
        <Loading />
      ) : (
        rows.map((r) => {
          const empty = !(parse(values[r.item] ?? '') > 0);
          const moved = !empty && parse(values[r.item]) !== r.rate && r.rate != null;
          return (
            <View key={r.item} style={styles.row}>
              <View style={{ flex: 1 }}>
                <Text style={styles.name}>{r.variant && r.family ? `${w(r.family)} · ${w(r.variant)}` : item(r.item, r.nameHi)}</Text>
                <Text style={styles.sub}>{r.rate != null ? w(`Kal: ₹${r.rate}/${UNIT[r.unit] ?? r.unit}`) : w('Naya — daam daaliye')}</Text>
              </View>
              <Text style={styles.rupee}>₹</Text>
              <TextInput
                value={values[r.item] ?? ''}
                onChangeText={(v) => setValues((s) => ({ ...s, [r.item]: v }))}
                keyboardType="decimal-pad"
                placeholder="0"
                placeholderTextColor={colors.muted}
                style={[styles.input, empty && styles.inputEmpty, moved && styles.inputMoved]}
              />
              <Text style={styles.per}>/{w(UNIT[r.unit] ?? r.unit)}</Text>
            </View>
          );
        })
      )}
      {rows ? (
        <View style={styles.footer}>
          {missing.length ? <Label muted>{`${missing.length} cheez ka daam baaki hai`}</Label> : <Label muted>{changed ? `${changed} daam badle` : 'Sab daam wahi'}</Label>}
          <Button big kind="ok" label={saving ? 'Save ho raha hai…' : 'Save karke aage badho'} onPress={save} disabled={saving || missing.length > 0} />
        </View>
      ) : null}
    </Screen>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: 'row', alignItems: 'center', gap: space.sm, paddingVertical: space.sm, borderBottomWidth: 1, borderBottomColor: colors.border },
  name: { fontSize: font.large, fontWeight: '700', color: colors.text },
  sub: { fontSize: font.small, color: colors.muted },
  rupee: { fontSize: font.large, fontWeight: '800', color: colors.text },
  per: { fontSize: font.small, color: colors.muted, width: 52 },
  input: { width: 96, borderWidth: 1, borderColor: colors.border, borderRadius: 10, paddingHorizontal: space.md, paddingVertical: 8, fontSize: font.large, color: colors.text, backgroundColor: colors.bg, textAlign: 'right' },
  inputEmpty: { borderColor: colors.danger, borderWidth: 2 },
  inputMoved: { borderColor: colors.ok, borderWidth: 2 },
  footer: { gap: space.sm, paddingVertical: space.lg },
});
