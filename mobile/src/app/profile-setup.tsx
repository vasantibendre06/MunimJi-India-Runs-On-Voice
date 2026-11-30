// Shop details: after the first sign-in (required), and from Settings (edit).
import { router } from 'expo-router';
import { useEffect, useState } from 'react';
import { Pressable, StyleSheet, Text, TextInput, View } from 'react-native';

import { ApiError } from '@/api/client';
import { api } from '@/api/endpoints';
import type { ShopType } from '@/api/types';
import { Button, Card, Label, Loading, Screen, T, Title } from '@/components/ui';
import { useLang } from '@/i18n/LanguageProvider';
import { colors, font, radius, space } from '@/theme';

const TYPES: { id: ShopType; label: string }[] = [
  { id: 'kirana', label: 'Kirana' },
  { id: 'fancy_gifts', label: 'Fancy & Gifts' },
  { id: 'books', label: 'Books' },
  { id: 'stationery', label: 'Stationery' },
  { id: 'pharmacy', label: 'Pharmacy' },
  { id: 'dairy', label: 'Dairy' },
  { id: 'bakery', label: 'Bakery' },
  { id: 'fruits_vegetables', label: 'Fruits & Vegetables' },
  { id: 'hardware', label: 'Hardware' },
  { id: 'other', label: 'Other' },
];

export default function ProfileSetup() {
  const { tx, w } = useLang();
  const [loaded, setLoaded] = useState(false);
  const [editing, setEditing] = useState(false);
  const [ownerName, setOwnerName] = useState('');
  const [shopName, setShopName] = useState('');
  const [address, setAddress] = useState('');
  const [locality, setLocality] = useState('');
  const [shopType, setShopType] = useState<ShopType | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void api.me().then((m) => {
      if (m.profile) {
        setEditing(true);
        setOwnerName(m.profile.ownerName);
        setShopName(m.profile.shopName);
        setAddress(m.profile.address);
        setLocality(m.profile.locality);
        setShopType(m.profile.shopType);
      }
    }).catch(() => undefined).finally(() => setLoaded(true));
  }, []);

  const complete = ownerName.trim() && shopName.trim() && address.trim() && locality.trim() && shopType;

  const save = async () => {
    if (!complete || !shopType) return;
    setSaving(true);
    setError(null);
    try {
      await api.saveProfile({ ownerName, shopName, address, locality, shopType });
      if (editing) router.back();
      else router.replace('/');
    } catch (e) {
      setError(e instanceof ApiError ? tx(e.spoken) : w('Save nahi hua. Dobara koshish kijiye.'));
      setSaving(false);
    }
  };

  if (!loaded) return <Screen><Loading /></Screen>;

  const field = (label: string, value: string, set: (v: string) => void, placeholder: string, multiline = false) => (
    <View style={{ gap: 4 }}>
      <T style={styles.label}>{label}</T>
      <TextInput value={value} onChangeText={set} placeholder={placeholder} placeholderTextColor={colors.muted} multiline={multiline}
        style={[styles.input, multiline && { minHeight: 70, textAlignVertical: 'top' }]} />
    </View>
  );

  return (
    <Screen>
      <Title>{editing ? 'Dukaan ki jaankari' : 'Apni dukaan ki jaankari bhariye'}</Title>
      <Card>
        {field('Dukaandar ka naam', ownerName, setOwnerName, 'Ramesh Sharma')}
        {field('Dukaan ka naam', shopName, setShopName, 'Sharma Kirana Store')}
        {field('Dukaan ka pata', address, setAddress, 'Shop 4, MG Road', true)}
        {field('Ilaaka', locality, setLocality, 'Kothrud, Pune')}
        <T style={styles.label}>Dukaan kis prakar ki hai</T>
        <View style={styles.types}>
          {TYPES.map((t) => (
            <Pressable key={t.id} onPress={() => setShopType(t.id)} style={[styles.type, shopType === t.id && styles.typeActive]}>
              <Text style={[styles.typeText, shopType === t.id && styles.typeTextActive]}>{w(t.label)}</Text>
            </Pressable>
          ))}
        </View>
      </Card>
      {error ? <Card tone="danger"><Label>{error}</Label></Card> : null}
      <Button big kind="ok" label={saving ? 'Save ho raha hai…' : editing ? 'Save' : 'Save karke shuru karo'} onPress={save} disabled={saving || !complete} />
    </Screen>
  );
}

const styles = StyleSheet.create({
  label: { fontSize: font.small, color: colors.muted, fontWeight: '700', marginTop: space.sm },
  input: { borderWidth: 1, borderColor: colors.border, borderRadius: radius.md, paddingHorizontal: space.md, paddingVertical: 10, fontSize: font.large, color: colors.text, backgroundColor: colors.bg },
  types: { flexDirection: 'row', flexWrap: 'wrap', gap: space.sm },
  type: { paddingVertical: space.sm, paddingHorizontal: space.md, borderRadius: radius.pill, borderWidth: 1, borderColor: colors.border, backgroundColor: colors.card },
  typeActive: { backgroundColor: colors.primary, borderColor: colors.primary },
  typeText: { fontSize: font.body, color: colors.text, fontWeight: '600' },
  typeTextActive: { color: colors.primaryText },
});
