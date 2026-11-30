// Stock (spec §3): quantity, 14-day average use, days left; watched items flagged when low.
// Tap an item to fix its name, Hindi name, unit or price.
import { useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';

import { api } from '@/api/endpoints';
import type { StockRow } from '@/api/types';
import { ItemEditor } from '@/components/ItemEditor';
import { useLang } from '@/i18n/LanguageProvider';
import { Card, ErrorNote, Label, Loading, Screen, Title } from '@/components/ui';
import { useResource } from '@/state/useResource';
import { colors, font, space } from '@/theme';

export default function Stock() {
  const { data, error, loading, refresh } = useResource(() => api.stock());
  const low = (data ?? []).filter((s) => s.low);
  const { item, w, lang } = useLang();
  const [editing, setEditing] = useState<StockRow | null>(null);
  const [note, setNote] = useState<string | null>(null);

  return (
    <Screen refreshing={loading} onRefresh={refresh}>
      <Title>Stock</Title>
      {error ? <ErrorNote message={error} onRetry={refresh} /> : null}
      {!data && loading ? <Loading /> : null}
      {low.length > 0 ? (
        <Card tone="danger">
          {low.map((s) => <Label key={s.item} bold>{s.item}: {s.quantity} {s.unit} — {s.daysLeft ?? '?'} din ka</Label>)}
        </Card>
      ) : null}
      {note ? <Card tone="ok"><Label>{note}</Label></Card> : null}
      {editing ? (
        <ItemEditor
          row={editing}
          onCancel={() => setEditing(null)}
          onDone={(m) => { setEditing(null); setNote(m); void refresh(); }}
        />
      ) : null}
      {data?.map((s) => (
        <Pressable key={s.item} style={styles.row} onPress={() => { setNote(null); setEditing(s); }} accessibilityLabel={`${s.item} badlo`}>
          <View style={{ flex: 1 }}>
            <Label bold>{lang === 'hinglish' ? `${s.item}${s.nameHi ? `  ${s.nameHi}` : ''}` : item(s.item, s.nameHi)}{s.watched ? '  👁' : ''}</Label>
            <Label muted size="small">
              {s.rate != null ? `₹${s.rate}/${s.unit} · ` : ''}Roz ~{s.avgDailyUse} {s.unit}{s.daysLeft != null ? ` · ${s.daysLeft} din chalega` : ''}
            </Label>
          </View>
          <Text style={[styles.qty, s.low && { color: colors.danger }]}>{s.quantity} {w(s.unit)}</Text>
          <Text style={styles.edit}>✎</Text>
        </Pressable>
      ))}
      <Label muted size="small">✎ dabakar naam, unit ya daam theek kijiye. 👁 = aapne kaha tha "kam ho toh bata dena". Maal aane par boliye: “50 kilo chawal aaya, 2000 rupaye”.</Label>
    </Screen>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: 'row', alignItems: 'center', paddingVertical: space.md, borderBottomWidth: 1, borderBottomColor: colors.border },
  qty: { fontSize: font.large, fontWeight: '800', color: colors.text },
  edit: { fontSize: font.large, color: colors.muted, paddingLeft: space.sm },
});
