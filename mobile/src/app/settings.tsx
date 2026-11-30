// Settings: account (shop details, sign out), language, self-learning status, server address, Bluetooth printer, offline Hindi speech model, wake word status, demo reset.
import { useEffect, useState } from 'react';

import { API_URL } from '@/api/client';
import { api } from '@/api/endpoints';
import { type PrinterInfo, savedPrinter, savePrinter, scanPrinters } from '@/bills/printer';
import { router } from 'expo-router';

import type { ShopProfile } from '@/api/types';
import { LearningCard } from '@/components/LearningCard';
import { LanguagePicker } from '@/components/LanguagePicker';
import { Button, Card, Label, Row, Screen } from '@/components/ui';
import { downloadHindiModel } from '@/voice/recognizer';
import { voiceInfo } from '@/voice/tts';
import { wakeWordConfigured } from '@/voice/wakeword';

export default function Settings() {
  const [printer, setPrinter] = useState<PrinterInfo | null>(null);
  const [found, setFound] = useState<PrinterInfo[]>([]);
  const [note, setNote] = useState<string | null>(null);
  const [scanning, setScanning] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);

  const [voice, setVoice] = useState('');
  const [me, setMe] = useState<{ phone: string; profile: ShopProfile | null } | null>(null);
  useEffect(() => {
    void api.me().then(setMe).catch(() => undefined);
    void voiceInfo().then(setVoice);
    void savedPrinter().then(setPrinter);
  }, []);

  const scan = async () => {
    setScanning(true);
    try {
      setFound(await scanPrinters());
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    } finally {
      setScanning(false);
    }
  };

  return (
    <Screen>
      <Card>
        <Label bold>{me?.profile?.shopName ?? 'Meri dukaan'}</Label>
        {me?.profile ? <Label muted>{`${me.profile.ownerName} · ${me.profile.locality}`}</Label> : null}
        {me ? <Label muted>{`+91 ${me.phone}`}</Label> : null}
        <Row>
          <Button kind="ghost" label="Dukaan ki jaankari badliye" onPress={() => router.push('/profile-setup')} />
          <Button kind="danger" label="Sign out" onPress={() => router.push('/signout')} />
        </Row>
      </Card>

      <Card>
        <Label bold>Bhasha / Language</Label>
        <LanguagePicker />
      </Card>

      <LearningCard />

      <Card>
        <Label bold>Server</Label>
        <Label muted>{API_URL}</Label>
        <Label muted size="small">Badalne ke liye mobile/.env mein EXPO_PUBLIC_API_URL likhiye.</Label>
      </Card>

      <Card>
        <Label bold>Bluetooth printer (58 mm)</Label>
        <Label muted>{printer ? `Chuna hua: ${printer.name}` : 'Koi printer nahi chuna'}</Label>
        <Button label={scanning ? 'Dhoondh raha hoon…' : 'Printer dhoondho'} onPress={scan} disabled={scanning} />
        <Row>
          {found.map((p) => (
            <Button key={p.id} kind="ghost" label={p.name} onPress={async () => { await savePrinter(p); setPrinter(p); setNote(`${p.name} chun liya.`); }} />
          ))}
        </Row>
      </Card>

      <Card>
        <Label bold>Awaaz (TTS)</Label>
        <Label muted>{voice}</Label>
      </Card>

      <Card>
        <Label bold>Bina internet ke Hindi (speech model)</Label>
        <Button kind="ghost" label="Hindi model download karo" onPress={async () => setNote(`Hindi model: ${await downloadHindiModel()}`)} />
      </Card>

      <Card>
        <Label bold>Wake word “MunimJi”</Label>
        {wakeWordConfigured() ? (
          <Label muted>Chalu — “MunimJi” bolte hi sunega (on-device, silent, bina internet). Baaki samay mic band.</Label>
        ) : (
          <Label muted>Band — mic sirf tab chalta hai jab aap mic dabate hain. “MunimJi” bolkar bulane ke liye Picovoice AccessKey + munimji_android.ppn chahiye.</Label>
        )}
      </Card>

      <Card tone="warn">
        <Label bold>Demo reset</Label>
        <Label muted size="small">Saara data mitakar demo dukaan dobara load karega.</Label>
        {confirmReset ? (
          <Row>
            <Button kind="danger" label="Haan, reset karo" onPress={async () => { const r = await api.reset(); setNote(`Reset: ${r.entries} entries`); setConfirmReset(false); }} />
            <Button kind="ghost" label="Nahi" onPress={() => setConfirmReset(false)} />
          </Row>
        ) : (
          <Button kind="ghost" label="Reset demo" onPress={() => setConfirmReset(true)} />
        )}
      </Card>
      {note ? <Label muted>{note}</Label> : null}
    </Screen>
  );
}
