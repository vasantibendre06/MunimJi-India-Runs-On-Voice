// Dashboard (spec §3): sales, UPI vs cash, top items, busy hours/days, udhaar, expenses.
// Every number comes from the server's calc over stored entries.
import { useState } from 'react';

import { api } from '@/api/endpoints';
import type { Period } from '@/api/types';
import { Legend, RankedBars, StackedBars, StatTile } from '@/components/charts';
import { Card, ErrorNote, Label, Loading, PeriodSwitch, Row, Screen, Title } from '@/components/ui';
import { useResource } from '@/state/useResource';
import { colors, rupees } from '@/theme';

const DAYS = ['Ravi', 'Som', 'Mangal', 'Budh', 'Guru', 'Shukra', 'Shani'];

export default function Dashboard() {
  const [period, setPeriod] = useState<Period>('week');
  const { data, error, loading, refresh } = useResource(() => api.dashboard(period), [period]);

  return (
    <Screen refreshing={loading} onRefresh={refresh}>
      <Title>Hisaab</Title>
      <PeriodSwitch value={period} onChange={setPeriod} />
      {error ? <ErrorNote message={error} onRetry={refresh} /> : null}
      {!data && loading ? <Loading /> : null}
      {data ? (
        <>
          <Row>
            <StatTile label="Kul bikri" value={data.sales.total} />
            <StatTile label="UPI" value={data.sales.upi} color={colors.upi} />
            <StatTile label="Cash" value={data.sales.cash} color={colors.cash} />
            <StatTile label="Udhaar diya" value={data.sales.udhaar} color={colors.udhaar} />
            <StatTile label="Kharcha" value={data.expenses} />
            <StatTile label="Kul udhaar baaki" value={data.udhaarTotal} color={colors.udhaar} />
          </Row>

          <Card>
            <Label bold>Pichhle 14 din</Label>
            <StackedBars
              bars={data.daily.map((d) => ({
                label: d.day.slice(8),
                parts: [
                  { value: d.udhaar, color: colors.udhaar },
                  { value: d.cash, color: colors.cash },
                  { value: d.upi, color: colors.upi },
                ],
              }))}
            />
            <Legend items={[{ label: 'UPI', color: colors.upi }, { label: 'Cash', color: colors.cash }, { label: 'Udhaar', color: colors.udhaar }]} />
          </Card>

          <Card>
            <Label bold>Sabse zyada bika</Label>
            <RankedBars rows={data.topItems.map((t) => ({ label: `${t.item} (${t.quantity} ${t.unit ?? ''})`, value: t.times }))} format={(n) => `${n} baar`} />
          </Card>

          <Card>
            <Label bold>Bheed ka samay</Label>
            <RankedBars
              rows={data.busyHours.filter((h) => h.count > 0).sort((a, b) => b.count - a.count).slice(0, 5).map((h) => ({ label: `${h.key}:00 – ${h.key + 1}:00`, value: h.count }))}
              format={(n) => `${n} bikri`}
            />
          </Card>

          <Card>
            <Label bold>Din ke hisaab se</Label>
            <RankedBars rows={data.busyDays.map((d) => ({ label: DAYS[d.key] ?? String(d.key), value: d.total }))} format={rupees} />
          </Card>

          <Card>
            <Label bold>Udhaar baaki</Label>
            {data.udhaar.length === 0 ? <Label muted>Kisi ka udhaar nahi.</Label> : null}
            <RankedBars rows={data.udhaar.map((u) => ({ label: u.name, value: u.balance }))} format={rupees} />
          </Card>
          <Label muted size="small">Boliye: “Is hafte sabse zyada kya bika?” ya “Kitna udhaar baaki hai?”</Label>
        </>
      ) : null}
    </Screen>
  );
}
