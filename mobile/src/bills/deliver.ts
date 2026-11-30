// Giving the bill to the customer: Bluetooth print, PDF share, WhatsApp, SMS.
// Every delivery is logged on the bill (POST /api/bills/{no}/deliver). For WhatsApp/SMS the app
// opens the composer with the bill filled in; the owner presses send (server logs "sent (mock)").
import * as Print from 'expo-print';
import * as Sharing from 'expo-sharing';
import * as SMS from 'expo-sms';
import { Linking } from 'react-native';

import { api } from '@/api/endpoints';
import type { DeliveryChannel } from '@/api/types';
import { printReceipt } from './printer';

export interface DeliveryOutcome {
  ok: boolean;
  message: string;
}

const digits = (phone: string | null | undefined) => (phone ?? '').replace(/[^\d]/g, '');

async function log(billNo: string, channel: DeliveryChannel, to?: string | null) {
  return api.deliverBill(billNo, channel, to).catch(() => null);
}

export async function printBill(billNo: string): Promise<DeliveryOutcome> {
  try {
    await printReceipt(await api.billReceipt(billNo));
    await log(billNo, 'print');
    return { ok: true, message: 'Bill print ho gaya.' };
  } catch (e) {
    return { ok: false, message: e instanceof Error ? e.message : String(e) };
  }
}

export async function shareBillPdf(billNo: string): Promise<DeliveryOutcome> {
  const html = await api.billHtml(billNo);
  const { uri } = await Print.printToFileAsync({ html, width: 300 });
  if (await Sharing.isAvailableAsync()) {
    await Sharing.shareAsync(uri, { mimeType: 'application/pdf', UTI: '.pdf' });
  }
  await log(billNo, 'pdf');
  return { ok: true, message: 'PDF bill share kiya.' };
}

export async function whatsappBill(billNo: string, phone: string | null): Promise<DeliveryOutcome> {
  const res = await log(billNo, 'whatsapp', phone);
  const text = res?.message ?? (await api.billReceipt(billNo));
  // wa.me opens WhatsApp directly (no Android package-visibility setup needed).
  const url = `https://wa.me/${digits(phone)}?text=${encodeURIComponent(text)}`;
  try {
    await Linking.openURL(url);
    return { ok: true, message: 'WhatsApp khul gaya — bhej dijiye.' };
  } catch {
    return { ok: true, message: 'WhatsApp nahi khula; bill "sent (mock)" likha gaya.' };
  }
}

export async function smsBill(billNo: string, phone: string | null): Promise<DeliveryOutcome> {
  const res = await log(billNo, 'sms', phone);
  const text = res?.message ?? (await api.billReceipt(billNo));
  if (await SMS.isAvailableAsync()) {
    await SMS.sendSMSAsync(digits(phone) ? [digits(phone)] : [], text);
    return { ok: true, message: 'SMS taiyaar — bhej dijiye.' };
  }
  return { ok: true, message: 'SMS nahi hai is phone par; bill "sent (mock)" likha gaya.' };
}
