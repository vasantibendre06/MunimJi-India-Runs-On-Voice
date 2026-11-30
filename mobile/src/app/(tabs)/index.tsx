// Home (spec §3): big mic, live transcript, confirm card, "Dobara", tap-to-type,
// reminder/stock alerts, bill actions after saving, and demo controls (simulated UPI, closing).
import NetInfo from '@react-native-community/netinfo';
import { Link, router, useFocusEffect } from 'expo-router';
import { useCallback, useEffect, useRef, useState } from 'react';
import { StyleSheet, Text, TextInput, View } from 'react-native';

import { api } from '@/api/endpoints';
import type { Reminder, StockAlert } from '@/api/types';
import { scheduleDailyRateReminder } from '@/notify/rateReminder';
import { printBill, shareBillPdf, smsBill, whatsappBill } from '@/bills/deliver';
import { ConfirmCard } from '@/components/ConfirmCard';
import { MicButton } from '@/components/MicButton';
import { Button, Card, Label, Row, Screen, Title } from '@/components/ui';
import { flush, pending } from '@/offline/queue';
import { useVoiceFlow } from '@/state/useVoiceFlow';
import { useLang } from '@/i18n/LanguageProvider';
import { colors, font, space } from '@/theme';
import { releaseWakeWord, startWakeWord, wakeWordConfigured } from '@/voice/wakeword';

export default function Home() {
  const flow = useVoiceFlow();
  const { w, tx } = useLang();
  // Effects read the flow through a ref so they run once per idle period, not on every render.
  const flowRef = useRef(flow);
  flowRef.current = flow;
  const { state } = flow;
  const [typed, setTyped] = useState('');
  const [online, setOnline] = useState(true);
  const [queued, setQueued] = useState(0);
  const [due, setDue] = useState<Reminder[]>([]);
  const [alerts, setAlerts] = useState<StockAlert[]>([]);
  const [wakeOn, setWakeOn] = useState(false);
  const [lastPaymentTxn, setLastPaymentTxn] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  // Daily rates: 9 AM notification, and on the first open of the day the "Aaj ke rate" screen comes
  // first — Home is reached only after every price is filled in and saved.
  useEffect(() => { void scheduleDailyRateReminder().catch(() => false); }, []);
  useFocusEffect(useCallback(() => {
    void api.rates().then((card) => { if (card.needsCheck) router.push('/rates-today'); }).catch(() => undefined);
  }, []));

  // Owner-set reminders and watched-stock warnings, refreshed whenever Home is shown.
  const loadBanners = useCallback(async () => {
    const [d, a] = await Promise.all([api.dueReminders().catch(() => []), api.stockAlerts().catch(() => [])]);
    setDue(d);
    setAlerts(a);
    setQueued((await pending()).length);
  }, []);
  useFocusEffect(useCallback(() => { void loadBanners(); }, [loadBanners]));

  // Offline → online: send queued entries (idempotent, so retries never duplicate).
  useEffect(() => NetInfo.addEventListener((s) => {
    const isOnline = !!s.isConnected && s.isInternetReachable !== false;
    setOnline(isOnline);
    if (isOnline) void flush().then(loadBanners);
  }), [loadBanners]);

  // Wake word "MunimJi" (like "Hey Siri"): Porcupine's tiny on-device detector — silent, offline, no
  // speech recogniser running. Without its AccessKey there is no background listening at all: the
  // mic starts only when the owner taps it, and stops when the entry is done.
  const idle = state.phase === 'idle' || state.phase === 'done';
  useFocusEffect(useCallback(() => {
    if (!idle || !wakeWordConfigured()) return setWakeOn(false);
    void startWakeWord(() => flowRef.current.start()).then(setWakeOn);
    return () => void releaseWakeWord();
  }, [idle]));

  useEffect(() => { if (state.typedFallback) setTyped(state.typedFallback); }, [state.typedFallback]);

  const sendTyped = () => {
    if (!typed.trim()) return;
    flow.submitTyped(typed.trim());
    setTyped('');
  };

  const simulate = async (repeat: boolean) => {
    try {
      const p = await api.simulatePayment(repeat ? undefined : 240, repeat ? lastPaymentTxn ?? undefined : undefined);
      setLastPaymentTxn(p.payment.txnId);
      await flow.announcePayment(p);
    } catch {
      setToast('Server se jud nahi paaye.');
    }
  };

  const deliver = async (fn: () => Promise<{ message: string }>) => {
    try {
      setToast((await fn()).message);
    } catch (e) {
      setToast(e instanceof Error ? e.message : String(e));
    }
  };

  const bill = state.saved?.billNo ?? null;
  const showCard = state.draft && (state.phase === 'confirm' || state.phase === 'ask' || state.phase === 'correct');

  return (
    <Screen>
      <View style={styles.header}>
        <Title>MunimJi</Title>
        <Row>
          <Text style={[styles.pill, { backgroundColor: online ? colors.okBg : colors.dangerBg, color: online ? colors.ok : colors.danger }]}>
            {w(online ? 'Online' : 'Offline')}{queued ? ` · ${queued} ${w('baaki')}` : ''}
          </Text>
          <Link href="/settings" style={styles.link}>⚙︎</Link>
        </Row>
      </View>

      {due.length > 0 ? (
        <Card tone="warn">
          {due.map((r) => <Label key={r.id} bold>{tx(r.prompt)}</Label>)}
          <Button kind="ghost" label="Yaad dilana kholo" onPress={() => router.push('/reminders')} />
        </Card>
      ) : null}
      {alerts.length > 0 ? (
        <Card tone="danger">{alerts.map((a) => <Label key={a.item} bold>{tx(a)}</Label>)}</Card>
      ) : null}

      <MicButton phase={state.phase} listening={flow.listening} onPress={flow.toggleMic} wakeWordOn={wakeOn} />

      {flow.listening && flow.partial ? <Text style={styles.partial}>“{flow.partial}”</Text> : null}
      {!flow.listening && state.heard ? <Label muted>{`Suna: “${state.heard}”`}</Label> : null}

      {showCard ? (
        <ConfirmCard draft={state.draft!} mode={state.phase as 'confirm' | 'ask' | 'correct'} onYes={flow.confirmYes} onNo={flow.confirmNo} onPick={flow.pick} onRemove={flow.removeItem} onSetRate={flow.setRate} />
      ) : state.message ? (
        <Card tone={state.phase === 'done' ? 'ok' : undefined}><Label size="large" bold>{tx(state.message)}</Label></Card>
      ) : null}

      {bill && state.phase === 'done' ? (
        <Card>
          <Label bold>{`Bill ${bill}`}</Label>
          <Row>
            <Button label="Print" onPress={() => deliver(() => printBill(bill))} />
            <Button label="WhatsApp" onPress={() => deliver(() => whatsappBill(bill, null))} />
            <Button label="PDF" onPress={() => deliver(() => shareBillPdf(bill))} />
            <Button label="SMS" onPress={() => deliver(() => smsBill(bill, null))} />
            <Button kind="ghost" label="Bill dekho" onPress={() => router.push(`/bill/${bill}`)} />
          </Row>
        </Card>
      ) : null}

      <Row>
        {state.phase !== 'idle' ? <Button kind="ghost" label="Chhodo" onPress={flow.cancel} /> : null}
      </Row>

      <Card>
        <Label muted>Ya type kijiye</Label>
        <TextInput
          value={typed}
          onChangeText={setTyped}
          onSubmitEditing={sendTyped}
          placeholder="do kilo chawal aur tel, Sharma ji ka"
          placeholderTextColor={colors.muted}
          style={styles.input}
          returnKeyType="send"
        />
        <Button label="Bhejo" onPress={sendTyped} disabled={!typed.trim()} />
      </Card>

      <Card>
        <Label muted>Demo</Label>
        <Row>
          <Button kind="ghost" label="UPI ₹240 aaya" onPress={() => simulate(false)} />
          <Button kind="ghost" label="Wahi payment dobara" onPress={() => simulate(true)} disabled={!lastPaymentTxn} />
          <Button kind="ghost" label="Din band (closing)" onPress={flow.closeDay} />
        </Row>
      </Card>

      {toast ? <Label muted>{toast}</Label> : null}
    </Screen>
  );
}

const styles = StyleSheet.create({
  header: { flexDirection: 'row', justifyContent: 'space-between', alignItems: 'center' },
  pill: { paddingHorizontal: space.md, paddingVertical: 4, borderRadius: 999, fontWeight: '700', overflow: 'hidden' },
  link: { fontSize: 26, color: colors.text, paddingHorizontal: space.sm },
  partial: { fontSize: font.large, color: colors.text, textAlign: 'center', fontStyle: 'italic' },
  input: { borderWidth: 1, borderColor: colors.border, borderRadius: 12, padding: space.md, fontSize: font.body, color: colors.text, backgroundColor: colors.bg },
});
