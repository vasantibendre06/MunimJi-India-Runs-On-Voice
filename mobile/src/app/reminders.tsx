// Reminders (spec §3/§7): owner-set only. A due udhaar reminder shows a polite Hindi draft;
// "Bhej do" marks it sent (WhatsApp mock). Stock watches are listed too.
import { useState } from 'react';
import { Text } from 'react-native';

import { api } from '@/api/endpoints';
import { Button, Card, ErrorNote, Label, Loading, Row, Screen } from '@/components/ui';
import { useResource } from '@/state/useResource';
import { colors, font, rupees } from '@/theme';
import { say } from '@/voice/tts';

export default function Reminders() {
  const { data, error, loading, refresh } = useResource(() => api.reminders());
  const [note, setNote] = useState<string | null>(null);
  const today = new Date().toISOString().slice(0, 10);

  const send = async (id: string) => {
    const res = await api.sendReminder(id);
    setNote(`WhatsApp: ${res.delivery.status} → ${res.delivery.to ?? 'customer'}`);
    await say({ show: 'Bhej diya.', say: 'भेज दिया।' });
    await refresh();
  };

  return (
    <Screen refreshing={loading} onRefresh={refresh}>
      {error ? <ErrorNote message={error} onRetry={refresh} /> : null}
      {!data && loading ? <Loading /> : null}
      {note ? <Card tone="ok"><Label>{note}</Label></Card> : null}
      {data?.length === 0 ? <Label muted>Koi yaad dilana nahi. Boliye: “Sharma ji ka 500, Shanivaar ko yaad dilana”.</Label> : null}
      {data?.map((r) => {
        const isDue = r.kind === 'udhaar' && r.status === 'pending' && (r.remindOn ?? '9999') <= today;
        return (
          <Card key={r.id} tone={isDue ? 'warn' : undefined}>
            {r.kind === 'udhaar' ? (
              <>
                <Label bold size="large">{r.customer?.name ?? '?'} — {rupees(r.amount ?? r.balance)}</Label>
                <Label muted>Tarikh: {r.remindOn} · Abhi baaki: {rupees(r.balance)} · {r.status}</Label>
                {isDue && r.draft ? (
                  <>
                    <Text style={{ fontSize: font.body, color: colors.text }}>{r.draft.hi}</Text>
                    <Row>
                      <Button kind="ok" label="Bhej do" onPress={() => send(r.id)} />
                      <Button kind="ghost" label="Rehne do" onPress={async () => { await api.dismissReminder(r.id); await refresh(); }} />
                    </Row>
                  </>
                ) : null}
              </>
            ) : (
              <>
                <Label bold>Stock: {r.item} kam hone par batana</Label>
                <Label muted>{r.status}</Label>
              </>
            )}
          </Card>
        );
      })}
    </Screen>
  );
}
