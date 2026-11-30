// Udhaar (spec §3): who owes what, computed from entries on the server.
import { router } from 'expo-router';
import { StyleSheet, Text, View } from 'react-native';

import { api } from '@/api/endpoints';
import { Button, Card, ErrorNote, Label, Loading, Screen, Title } from '@/components/ui';
import { useResource } from '@/state/useResource';
import { colors, font, rupees, space } from '@/theme';

export default function Udhaar() {
  const { data, error, loading, refresh } = useResource(() => api.udhaar());
  const owing = (data ?? []).filter((c) => c.balance > 0);
  const total = owing.reduce((s, c) => s + c.balance, 0);

  return (
    <Screen refreshing={loading} onRefresh={refresh}>
      <Title>Udhaar</Title>
      {error ? <ErrorNote message={error} onRetry={refresh} /> : null}
      {!data && loading ? <Loading /> : null}
      {data ? (
        <>
          <Card tone={total > 0 ? 'danger' : 'ok'}>
            <Label muted>Kul baaki</Label>
            <Text style={styles.total}>{rupees(total)}</Text>
            <Label muted>{owing.length} log</Label>
          </Card>
          {data.map((c) => (
            <View key={c.id} style={styles.row}>
              <View style={{ flex: 1 }}>
                <Label bold>{c.name}</Label>
                <Label muted size="small">
                  {c.lastCredit ? `Udhaar: ${c.lastCredit.slice(0, 10)}` : ''}{c.lastPayment ? ` · Wapsi: ${c.lastPayment.slice(0, 10)}` : ''}
                </Label>
              </View>
              <Text style={[styles.balance, { color: c.balance > 0 ? colors.udhaar : colors.ok }]}>{rupees(c.balance)}</Text>
            </View>
          ))}
          <Button kind="ghost" label="Yaad dilana dekhein" onPress={() => router.push('/reminders')} />
          <Label muted size="small">Yaad dilane ke liye boliye: “Sharma ji ka 500, Shanivaar ko yaad dilana”.</Label>
        </>
      ) : null}
    </Screen>
  );
}

const styles = StyleSheet.create({
  total: { fontSize: font.huge, fontWeight: '800', color: colors.text },
  row: { flexDirection: 'row', alignItems: 'center', paddingVertical: space.md, borderBottomWidth: 1, borderBottomColor: colors.border },
  balance: { fontSize: font.large, fontWeight: '800' },
});
