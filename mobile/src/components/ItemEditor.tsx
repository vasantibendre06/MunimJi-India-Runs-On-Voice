// Stock screen: fix an item — name, Hindi name, unit, price. Renaming onto an existing item merges them;
// the old name keeps working when spoken.
import { useState } from 'react';
import { StyleSheet, Text, TextInput, View } from 'react-native';

import { api } from '@/api/endpoints';
import type { StockRow, Unit } from '@/api/types';
import { colors, font, space } from '@/theme';
import { Button, Card, Label, Row, T } from './ui';

const UNITS: { unit: Unit; label: string }[] = [
  { unit: 'kg', label: 'kilo' }, { unit: 'g', label: 'gram' }, { unit: 'l', label: 'litre' },
  { unit: 'ml', label: 'ml' }, { unit: 'pcs', label: 'piece' }, { unit: 'dozen', label: 'dozen' }, { unit: 'pack', label: 'packet' },
];

export function ItemEditor({ row, onDone, onCancel }: { row: StockRow; onDone: (message: string) => void; onCancel: () => void }) {
  const [name, setName] = useState(row.item);
  const [nameHi, setNameHi] = useState(row.nameHi ?? '');
  const [unit, setUnit] = useState<Unit>(row.unit);
  const [rate, setRate] = useState(row.rate != null ? String(row.rate) : '');
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const save = async () => {
    const r = Number(rate.replace(',', '.'));
    setSaving(true);
    try {
      const saved = await api.editItem(row.item, {
        name: name.trim() !== row.item ? name.trim() : undefined,
        nameHi: nameHi.trim() && nameHi.trim() !== row.nameHi ? nameHi.trim() : undefined,
        unit: unit !== row.unit ? unit : undefined,
        rate: r > 0 && r !== row.rate ? r : undefined,
      });
      onDone(saved.item !== row.item ? `"${row.item}" ab "${saved.item}" hai.` : `${saved.item} save ho gaya.`);
    } catch {
      setError('Save nahi hua. Dobara koshish kijiye.');
      setSaving(false);
    }
  };

  return (
    <Card tone="warn">
      <Label bold>Badliye: {row.item}</Label>
      <T style={styles.label}>Naam (English mein)</T>
      <TextInput value={name} onChangeText={setName} autoCapitalize="none" style={styles.input} />
      <T style={styles.label}>Hindi naam</T>
      <TextInput value={nameHi} onChangeText={setNameHi} placeholder="जैसे काला नमक" placeholderTextColor={colors.muted} style={styles.input} />
      <T style={styles.label}>Kis hisaab se bikta hai</T>
      <Row>
        {UNITS.map((u) => (
          <Button key={u.unit} kind={u.unit === unit ? 'primary' : 'ghost'} label={u.label} onPress={() => setUnit(u.unit)} />
        ))}
      </Row>
      <T style={styles.label}>{`Daam (₹ per ${UNITS.find((u) => u.unit === unit)?.label})`}</T>
      <View style={styles.priceRow}>
        <Text style={styles.rupee}>₹</Text>
        <TextInput value={rate} onChangeText={setRate} keyboardType="decimal-pad" style={[styles.input, { flex: 1 }]} />
      </View>
      {name.trim().toLowerCase() !== row.item ? (
        <Label muted size="small">Purana naam “{row.item}” bolne par bhi samjhega. Agar naya naam pehle se hai to dono jud jayenge.</Label>
      ) : null}
      {error ? <Label>{error}</Label> : null}
      <Row>
        <Button kind="ok" label={saving ? 'Save ho raha hai…' : 'Save'} onPress={save} disabled={saving || !name.trim()} />
        <Button kind="ghost" label="Rehne do" onPress={onCancel} />
      </Row>
    </Card>
  );
}

const styles = StyleSheet.create({
  label: { fontSize: font.small, color: colors.muted, marginTop: space.sm },
  input: { borderWidth: 1, borderColor: colors.border, borderRadius: 10, paddingHorizontal: space.md, paddingVertical: 8, fontSize: font.large, color: colors.text, backgroundColor: colors.bg },
  priceRow: { flexDirection: 'row', alignItems: 'center', gap: space.sm },
  rupee: { fontSize: font.large, fontWeight: '800', color: colors.text },
});
