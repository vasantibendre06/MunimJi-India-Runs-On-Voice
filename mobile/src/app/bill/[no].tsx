// One bill: the printed receipt as text, delivery buttons (print / WhatsApp / PDF / SMS), and the delivery log.
import { useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { Platform, StyleSheet, Text } from 'react-native';

import { api } from '@/api/endpoints';
import { printBill, shareBillPdf, smsBill, whatsappBill } from '@/bills/deliver';
import { Button, Card, ErrorNote, Label, Loading, Row, Screen } from '@/components/ui';
import { useResource } from '@/state/useResource';
import { colors } from '@/theme';

export default function BillScreen() {
  const { no } = useLocalSearchParams<{ no: string }>();
  const { data, error, loading, refresh } = useResource(async () => ({ bill: await api.bill(no), receipt: await api.billReceipt(no) }), [no]);
  const [note, setNote] = useState<string | null>(null);

  const run = async (fn: () => Promise<{ message: string }>) => {
    try {
      setNote((await fn()).message);
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    }
    await refresh();
  };

  if (error) return <Screen><ErrorNote message={error} onRetry={refresh} /></Screen>;
  if (!data) return <Screen>{loading ? <Loading /> : null}</Screen>;
  const phone = data.bill.customerPhone;

  return (
    <Screen refreshing={loading} onRefresh={refresh}>
      <Card>
        <Text style={styles.receipt}>{data.receipt}</Text>
      </Card>
      <Row>
        <Button label="Print" onPress={() => run(() => printBill(no))} />
        <Button label="WhatsApp" onPress={() => run(() => whatsappBill(no, phone))} />
        <Button label="PDF" onPress={() => run(() => shareBillPdf(no))} />
        <Button label="SMS" onPress={() => run(() => smsBill(no, phone))} />
      </Row>
      {note ? <Label muted>{note}</Label> : null}
      {data.bill.deliveries.length > 0 ? (
        <Card>
          <Label bold>Diya gaya</Label>
          {data.bill.deliveries.map((d, i) => <Label key={i} muted>{d.at.slice(11, 16)} · {d.channel} · {d.status}{d.to ? ` · ${d.to}` : ''}</Label>)}
        </Card>
      ) : null}
    </Screen>
  );
}

const styles = StyleSheet.create({
  receipt: { fontFamily: Platform.select({ android: 'monospace', ios: 'Menlo', default: 'monospace' }), fontSize: 13, color: colors.text },
});
