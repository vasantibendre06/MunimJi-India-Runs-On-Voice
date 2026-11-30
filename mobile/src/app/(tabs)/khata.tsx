// Ledger (spec §3): every entry in the period, reversed ones struck through, totals from the server.
import { router } from 'expo-router';
import { useState } from 'react';
import { View } from 'react-native';

import { api } from '@/api/endpoints';
import type { Period } from '@/api/types';
import { EntryRow } from '@/components/EntryRow';
import { Card, ErrorNote, Label, Loading, PeriodSwitch, Row, Screen, Title } from '@/components/ui';
import { useResource } from '@/state/useResource';
import { rupees } from '@/theme';

export default function Khata() {
  const [period, setPeriod] = useState<Period>('today');
  const { data, error, loading, refresh } = useResource(() => api.ledger(period), [period]);

  return (
    <Screen refreshing={loading} onRefresh={refresh}>
      <Title>Khata</Title>
      <PeriodSwitch value={period} onChange={setPeriod} />
      {error ? <ErrorNote message={error} onRetry={refresh} /> : null}
      {!data && loading ? <Loading /> : null}
      {data ? (
        <>
          <Card>
            <Row gap={16}>
              <Label bold>Bikri {rupees(data.totals.sales.total)}</Label>
              <Label muted>UPI {rupees(data.totals.sales.upi)}</Label>
              <Label muted>Cash {rupees(data.totals.sales.cash)}</Label>
              <Label muted>Udhaar {rupees(data.totals.sales.udhaar)}</Label>
            </Row>
            <Row gap={16}>
              <Label muted>Kharcha {rupees(data.totals.expenses)}</Label>
              <Label muted>Udhaar wapsi {rupees(data.totals.settlements)}</Label>
            </Row>
          </Card>
          <View>
            {data.rows.length === 0 ? <Label muted>Is samay koi entry nahi.</Label> : null}
            {data.rows.map((e) => (
              <EntryRow key={e.id} entry={e} onPress={e.billNo ? () => router.push(`/bill/${e.billNo}`) : undefined} />
            ))}
          </View>
        </>
      ) : null}
    </Screen>
  );
}
