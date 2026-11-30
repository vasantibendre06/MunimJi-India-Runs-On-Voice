// One ledger row. Reversed entries are struck through (they stay on record); reversals are marked.
import { Pressable, StyleSheet, Text, View } from 'react-native';

import type { Entry } from '@/api/types';
import { colors, font, rupees, space } from '@/theme';

const TYPE_LABEL: Record<Entry['type'], string> = {
  sale: 'Bikri', expense: 'Kharcha', restock: 'Maal aaya', settlement: 'Udhaar wapsi', reversal: 'Radd',
};

function how(e: Entry): { text: string; color: string } {
  if (e.type === 'sale' && e.creditStatus === 'credit') return { text: 'UDHAAR', color: colors.udhaar };
  if (e.paymentMethod === 'upi') return { text: 'UPI', color: colors.upi };
  if (e.paymentMethod === 'cash') return { text: 'CASH', color: colors.cash };
  return { text: '', color: colors.muted };
}

export function EntryRow({ entry, onPress }: { entry: Entry; onPress?: () => void }) {
  const reversed = entry.reversedBy != null;
  const m = how(entry);
  const items = entry.items.map((i) => `${i.quantity != null ? `${i.quantity} ${i.unit ?? ''} ` : ''}${i.name}`).join(', ');
  return (
    <Pressable onPress={onPress} disabled={!onPress} style={({ pressed }) => [styles.row, pressed && { opacity: 0.7 }]}>
      <View style={{ flex: 1, gap: 2 }}>
        <Text style={[styles.main, reversed && styles.struck]}>
          {TYPE_LABEL[entry.type]}{entry.customerName ? ` · ${entry.customerName}` : ''}{entry.supplier ? ` · ${entry.supplier}` : ''}
        </Text>
        {items || entry.note ? <Text style={[styles.sub, reversed && styles.struck]} numberOfLines={1}>{items || entry.note}</Text> : null}
        <Text style={styles.time}>
          {entry.createdAt.slice(11, 16)}{entry.billNo ? ` · ${entry.billNo}` : ''}{entry.source === 'owner_entered' && entry.type !== 'reversal' ? ' · owner-entered' : ''}
        </Text>
      </View>
      <View style={{ alignItems: 'flex-end' }}>
        <Text style={[styles.amount, reversed && styles.struck, entry.type === 'reversal' && { color: colors.muted }]}>{rupees(entry.amount)}</Text>
        {m.text ? <Text style={[styles.method, { color: m.color }]}>{m.text}</Text> : null}
      </View>
    </Pressable>
  );
}

const styles = StyleSheet.create({
  row: { flexDirection: 'row', paddingVertical: space.md, borderBottomWidth: 1, borderBottomColor: colors.border, gap: space.md },
  main: { fontSize: font.body, fontWeight: '700', color: colors.text },
  sub: { fontSize: font.small, color: colors.muted },
  time: { fontSize: 12, color: colors.muted },
  amount: { fontSize: font.large, fontWeight: '800', color: colors.text },
  method: { fontSize: 12, fontWeight: '800' },
  struck: { textDecorationLine: 'line-through', color: colors.muted },
});
