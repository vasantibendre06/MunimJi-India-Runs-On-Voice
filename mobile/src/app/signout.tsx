// Sign out of this phone. The shop's data stays safe on the server; sign in again with the same number.
import { router } from 'expo-router';
import { useEffect, useState } from 'react';

import { api } from '@/api/endpoints';
import { clearSession, loadSession } from '@/auth/session';
import { Button, Card, Label, Screen, Title } from '@/components/ui';

export default function SignOut() {
  const [phone, setPhone] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    void loadSession().then((s) => setPhone(s?.phone ?? null));
  }, []);

  const signOut = async () => {
    setBusy(true);
    await api.logout().catch(() => undefined); // offline: still sign out on this phone
    await clearSession();
    router.replace('/login');
  };

  return (
    <Screen>
      <Title>Sign out</Title>
      <Card>
        <Label bold>Kya aap sign out karna chahte hain?</Label>
        {phone ? <Label muted>{`+91 ${phone}`}</Label> : null}
        <Label muted size="small">Aapka saara data surakshit hai. Isi number se sign in karke wapas aa sakte hain.</Label>
      </Card>
      <Button big kind="danger" label={busy ? 'Sign out ho raha hai…' : 'Haan, sign out karo'} onPress={signOut} disabled={busy} />
      <Button kind="ghost" label="Nahi, wapas jao" onPress={() => router.back()} />
    </Screen>
  );
}
