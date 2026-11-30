// Sign in: choose the script → mobile number → 6-digit OTP. One mobile number = one shop.
// Demo mode: no SMS yet — the code is shown on this screen (and in the backend log).
import { router } from 'expo-router';
import { useEffect, useState } from 'react';
import { StyleSheet, Text, TextInput, View } from 'react-native';

import { ApiError, OfflineError } from '@/api/client';
import { api } from '@/api/endpoints';
import { saveSession } from '@/auth/session';
import { LanguagePicker } from '@/components/LanguagePicker';
import { Button, Card, Label, Screen, T, Title } from '@/components/ui';
import { useLang } from '@/i18n/LanguageProvider';
import { colors, font, radius, space } from '@/theme';

const RESEND_SECS = 30;

export default function Login() {
  const { tx, w } = useLang();
  const [phone, setPhone] = useState('');
  const [code, setCode] = useState('');
  const [sentTo, setSentTo] = useState<string | null>(null);
  const [devCode, setDevCode] = useState<string | null>(null);
  const [wait, setWait] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (wait <= 0) return;
    const t = setTimeout(() => setWait((s) => s - 1), 1000);
    return () => clearTimeout(t);
  }, [wait]);

  const fail = (e: unknown) => setError(e instanceof ApiError ? tx(e.spoken) : e instanceof OfflineError ? w('Server se jud nahi paaye. Internet dekhiye.') : String(e));

  const sendOtp = async () => {
    setBusy(true);
    setError(null);
    try {
      const r = await api.requestOtp(phone);
      setSentTo(r.phone);
      setDevCode(r.devCode);
      setCode('');
      setWait(RESEND_SECS);
    } catch (e) {
      fail(e);
    } finally {
      setBusy(false);
    }
  };

  const verify = async () => {
    if (!sentTo) return;
    setBusy(true);
    setError(null);
    try {
      const r = await api.verifyOtp(sentTo, code);
      await saveSession({ token: r.token, phone: r.phone, shopId: r.shopId });
      router.replace(r.profile ? '/' : '/profile-setup');
    } catch (e) {
      fail(e);
      setBusy(false);
    }
  };

  return (
    <Screen>
      <Title>MunimJi</Title>
      <Card>
        <Label bold>Bhasha chuniye / Choose language</Label>
        <LanguagePicker />
      </Card>

      {!sentTo ? (
        <Card>
          <Label bold>Mobile number</Label>
          <View style={styles.phoneRow}>
            <Text style={styles.prefix}>+91</Text>
            <TextInput
              value={phone}
              onChangeText={(v) => setPhone(v.replace(/[^\d]/g, '').slice(0, 10))}
              keyboardType="number-pad"
              placeholder="98765 43210"
              placeholderTextColor={colors.muted}
              style={[styles.input, { flex: 1 }]}
              maxLength={10}
            />
          </View>
          <Button big label={busy ? 'Bhej raha hoon…' : 'OTP bhejo'} onPress={sendOtp} disabled={busy || phone.length !== 10} />
        </Card>
      ) : (
        <Card>
          <Label bold>{`+91 ${sentTo} par code bheja`}</Label>
          {devCode ? (
            <View style={styles.devBox}>
              <T style={styles.devLabel}>Demo code (abhi SMS nahi)</T>
              <Text style={styles.devCode}>{devCode}</Text>
            </View>
          ) : null}
          <TextInput
            value={code}
            onChangeText={(v) => setCode(v.replace(/[^\d]/g, '').slice(0, 6))}
            keyboardType="number-pad"
            placeholder="______"
            placeholderTextColor={colors.muted}
            style={[styles.input, styles.codeInput]}
            maxLength={6}
            autoFocus
          />
          <Button big kind="ok" label={busy ? 'Ho raha hai…' : 'Sign in karo'} onPress={verify} disabled={busy || code.length !== 6} />
          <View style={styles.row}>
            <Button kind="ghost" label={wait > 0 ? `Naya code ${wait}s mein` : 'Naya code bhejo'} onPress={sendOtp} disabled={busy || wait > 0} />
            <Button kind="ghost" label="Number badlo" onPress={() => { setSentTo(null); setDevCode(null); setError(null); }} />
          </View>
        </Card>
      )}
      {error ? <Card tone="danger"><Label>{error}</Label></Card> : null}
    </Screen>
  );
}

const styles = StyleSheet.create({
  phoneRow: { flexDirection: 'row', alignItems: 'center', gap: space.sm },
  prefix: { fontSize: font.large, fontWeight: '800', color: colors.text },
  input: { borderWidth: 1, borderColor: colors.border, borderRadius: radius.md, paddingHorizontal: space.md, paddingVertical: 10, fontSize: font.large, color: colors.text, backgroundColor: colors.bg },
  codeInput: { fontSize: font.huge, letterSpacing: 10, textAlign: 'center' },
  devBox: { backgroundColor: colors.warnBg, borderRadius: radius.md, padding: space.md, alignItems: 'center' },
  devLabel: { fontSize: font.small, color: colors.warn, fontWeight: '700' },
  devCode: { fontSize: font.huge, fontWeight: '800', letterSpacing: 6, color: colors.text },
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: space.sm },
});
