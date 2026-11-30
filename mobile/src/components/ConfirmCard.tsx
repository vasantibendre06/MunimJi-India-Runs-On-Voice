// The confirm card (spec §3): read-back + "Haan" / "Nahi", or one question with choice buttons.
// Each line shows qty × rate; tap the price (or "Daam daalein" on a new item) to type today's rate.
import { useState } from 'react';
import { Pressable, StyleSheet, Text, TextInput, View } from 'react-native';

import type { Choice, Draft } from '@/api/types';
import { useLang } from '@/i18n/LanguageProvider';
import { colors, font, rupees, space } from '@/theme';
import { Button, Card, Label, Row } from './ui';

const INTENT_LABEL: Record<string, string> = {
  log_sale: 'Bikri', log_udhaar: 'Udhaar', settle_udhaar: 'Udhaar wapsi', log_expense: 'Kharcha', log_restock: 'Maal aaya',
  set_stock: 'Stock', set_reminder: 'Yaad dilana', correct_last: 'Pichli entry radd', query: 'Sawaal', set_rate: 'Rate badla', unknown: '?',
};

export function ConfirmCard({ draft, mode, onYes, onNo, onPick, onRemove, onSetRate }: {
  draft: Draft; mode: 'confirm' | 'ask' | 'correct'; onYes: () => void; onNo: () => void; onPick: (c: Choice) => void;
  /** ✕ on a line: remove it from the cart. */
  onRemove?: (index: number) => void;
  /** Price typed for a line (₹ per its unit). */
  onSetRate?: (index: number, rate: number) => void;
}) {
  const p = draft.parsed;
  const { w, tx, item } = useLang();
  const [editing, setEditing] = useState<number | null>(null);
  const [price, setPrice] = useState('');
  const savePrice = (i: number) => {
    const r = Number(price.replace(',', '.'));
    setEditing(null);
    setPrice('');
    // a piece-priced line said in dozens takes its price per dozen
    if (r > 0) onSetRate?.(i, perDozenView(draft.items[i]) ? r / 12 : r);
  };
  const asking = mode === 'ask' && draft.question;
  return (
    <Card tone={asking ? 'warn' : undefined}>
      <View style={styles.header}>
        <Text style={styles.badge}>{w(INTENT_LABEL[p.intent] ?? p.intent)}</Text>
        {p.source === 'upi_verified' ? <Text style={[styles.badge, styles.upi]}>{w('UPI verified')}</Text> : null}
        {p.intent === 'log_udhaar' ? <Text style={[styles.badge, styles.udhaar]}>{w('Udhaar')}</Text> : null}
      </View>

      {draft.items.length > 0 ? (
        <View style={{ gap: 2 }}>
          {draft.items.map((it, i) => {
            const line = it.quantity != null && it.rate != null ? lineTotal(it.quantity, it.unit, it.stockUnit ?? null, it.rate) : null;
            return (
              <View key={`${it.name}-${i}`} style={styles.lineRow}>
                <View style={styles.line}>
                <Label size="large">
                  {it.quantity != null ? (it.dozen ? `${it.quantity / 12} dozen ` : `${it.quantity} ${it.unit ?? ''} `) : ''}{it.name}{it.dozen && it.quantity != null ? ` (${it.quantity})` : ''}{it.known || it.variants?.length ? '' : '  (naya)'}
                </Label>
                {editing === i ? (
                  <View style={styles.priceRow}>
                    <Text style={styles.rupee}>₹</Text>
                    <TextInput
                      autoFocus
                      value={price}
                      onChangeText={setPrice}
                      keyboardType="decimal-pad"
                      placeholder={`per ${perDozenView(it) ? 'dozen' : it.stockUnit ?? it.unit ?? 'piece'}`}
                      placeholderTextColor={colors.muted}
                      returnKeyType="done"
                      onSubmitEditing={() => savePrice(i)}
                      style={styles.priceInput}
                    />
                    <Button kind="ok" label="Theek" onPress={() => savePrice(i)} />
                  </View>
                ) : it.rate != null ? (
                  <Pressable onPress={onSetRate ? () => { setEditing(i); setPrice(String(Math.round(it.rate! * (perDozenView(it) ? 12 : 1) * 100) / 100)); } : undefined}>
                    <Label muted>
                      @ {rupees(perDozenView(it) ? it.rate * 12 : it.rate)}/{perDozenView(it) ? 'dozen' : it.stockUnit ?? it.unit ?? ''}{line != null ? `  = ${rupees(line)}` : ''}{it.rateIsNew ? `  (${w('naya rate')})` : ''}{onSetRate ? '  ✎' : ''}
                    </Label>
                  </Pressable>
                ) : onSetRate ? (
                  <Button kind="ghost" label={`Daam daalein (₹ per ${it.stockUnit ?? it.unit ?? 'piece'})`} onPress={() => { setEditing(i); setPrice(''); }} />
                ) : null}
                </View>
                {onRemove ? (
                  <Pressable accessibilityLabel={`${it.name} hatao`} onPress={() => onRemove(i)} hitSlop={12} style={styles.remove}>
                    <Text style={styles.removeText}>✕</Text>
                  </Pressable>
                ) : null}
              </View>
            );
          })}
        </View>
      ) : null}
      {draft.customer ? <Label muted>{`Customer: ${draft.customer.display}`}</Label> : null}
      {draft.discount ? <Label muted>{`${w('Discount')}: −${rupees(draft.discount)}`}</Label> : null}
      {p.amount != null ? <Text style={styles.amount}>{rupees(p.amount)}</Text> : null}
      {draft.note ? <Label muted>{draft.note}</Label> : null}

      <Text style={styles.prompt}>{asking ? tx(draft.question) : tx(draft.readback)}</Text>

      {asking && draft.choices.length > 0 ? (
        <Row>
          {draft.choices.map((c, i) => <Button key={i} kind="ghost" label={c.label} onPress={() => onPick(c)} />)}
        </Row>
      ) : null}

      {mode === 'confirm' ? (
        <Row>
          <Button big kind="ok" label="Haan" onPress={onYes} />
          <Button big kind="danger" label="Nahi" onPress={onNo} />
        </Row>
      ) : null}
      {p.confidence < 0.7 ? <Label muted size="small">Bharosa kam: {Math.round(p.confidence * 100)}% — dhyan se dekhiye</Label> : null}
    </Card>
  );
}

/** Said in dozens but priced per piece (anda ₹7/piece): show and take the price per dozen (₹84). */
function perDozenView(it: Draft['items'][number]): boolean {
  return !!it.dozen && (it.stockUnit ?? 'pcs') === 'pcs';
}

/** quantity (converted to the stock unit) × rate. */
function lineTotal(q: number, unit: string | null, stockUnit: string | null, rate: number): number {
  const factor = unit === 'g' && stockUnit === 'kg' ? 0.001 : unit === 'ml' && stockUnit === 'l' ? 0.001
    : unit === 'pcs' && stockUnit === 'dozen' ? 1 / 12 : unit === 'dozen' && stockUnit === 'pcs' ? 12 : 1;
  return Math.round(q * factor * rate * 100) / 100;
}

const styles = StyleSheet.create({
  line: { gap: 0, flex: 1 },
  priceRow: { flexDirection: 'row', alignItems: 'center', gap: space.sm },
  rupee: { fontSize: font.large, fontWeight: '800', color: colors.text },
  priceInput: { flex: 1, borderWidth: 1, borderColor: colors.border, borderRadius: 10, paddingHorizontal: space.md, paddingVertical: 6, fontSize: font.large, color: colors.text, backgroundColor: colors.bg },
  lineRow: { flexDirection: 'row', alignItems: 'center', gap: space.sm, paddingVertical: 2 },
  remove: { width: 36, height: 36, borderRadius: 18, alignItems: 'center', justifyContent: 'center', backgroundColor: colors.dangerBg },
  removeText: { color: colors.danger, fontSize: 18, fontWeight: '800' },
  header: { flexDirection: 'row', gap: space.sm, flexWrap: 'wrap' },
  badge: { backgroundColor: colors.bg, color: colors.text, paddingHorizontal: space.sm, paddingVertical: 2, borderRadius: 6, fontWeight: '700', overflow: 'hidden' },
  upi: { color: colors.upi },
  udhaar: { color: colors.udhaar },
  amount: { fontSize: font.huge, fontWeight: '800', color: colors.text },
  prompt: { fontSize: font.large, fontWeight: '700', color: colors.primary },
});
