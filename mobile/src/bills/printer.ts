// Bluetooth (BLE) 58 mm thermal printer. Finds a printer, remembers it, writes ESC/POS bytes.
// Most cheap BLE printers expose one writable characteristic; we use the first one we find.
import AsyncStorage from '@react-native-async-storage/async-storage';
import { PermissionsAndroid, Platform } from 'react-native';
import { BleManager, type Device } from 'react-native-ble-plx';

import { chunk, encodeReceipt, toBase64 } from './escpos';

const SAVED_KEY = 'munimji.printer.v1';
const SCAN_MS = 6000;
const NAME_HINT = /print|pos|mtp|rpp|bt-?58|thermal|xp-|gp-/i;

let manager: BleManager | null = null;
const ble = () => (manager ??= new BleManager());

export interface PrinterInfo {
  id: string;
  name: string;
}

async function ensurePermissions(): Promise<boolean> {
  if (Platform.OS !== 'android') return true;
  const res = await PermissionsAndroid.requestMultiple([
    PermissionsAndroid.PERMISSIONS.BLUETOOTH_SCAN,
    PermissionsAndroid.PERMISSIONS.BLUETOOTH_CONNECT,
    PermissionsAndroid.PERMISSIONS.ACCESS_FINE_LOCATION,
  ]);
  return Object.values(res).every((v) => v === PermissionsAndroid.RESULTS.GRANTED);
}

/** Scan for nearby printers (by name). */
export async function scanPrinters(): Promise<PrinterInfo[]> {
  if (!(await ensurePermissions())) throw new Error('Bluetooth permission nahi mili');
  const found = new Map<string, PrinterInfo>();
  return new Promise((resolve) => {
    ble().startDeviceScan(null, null, (error, device) => {
      if (error) return;
      const name = device?.name ?? device?.localName ?? '';
      if (device && name && NAME_HINT.test(name)) found.set(device.id, { id: device.id, name });
    });
    setTimeout(() => {
      ble().stopDeviceScan();
      resolve([...found.values()]);
    }, SCAN_MS);
  });
}

export async function savePrinter(p: PrinterInfo): Promise<void> {
  await AsyncStorage.setItem(SAVED_KEY, JSON.stringify(p));
}

export async function savedPrinter(): Promise<PrinterInfo | null> {
  const raw = await AsyncStorage.getItem(SAVED_KEY);
  return raw ? (JSON.parse(raw) as PrinterInfo) : null;
}

async function writableCharacteristic(device: Device) {
  for (const service of await device.services()) {
    for (const c of await service.characteristics()) {
      if (c.isWritableWithResponse || c.isWritableWithoutResponse) return c;
    }
  }
  throw new Error('Printer mein likhne wala channel nahi mila');
}

/** Print a 32-column receipt (from GET /api/bills/{no}/receipt) on the saved printer. */
export async function printReceipt(receipt: string): Promise<void> {
  const printer = await savedPrinter();
  if (!printer) throw new Error('Pehle Settings mein printer chuniye');
  if (!(await ensurePermissions())) throw new Error('Bluetooth permission nahi mili');
  const device = await ble().connectToDevice(printer.id, { timeout: 8000 });
  try {
    await device.discoverAllServicesAndCharacteristics();
    const ch = await writableCharacteristic(device);
    for (const part of chunk(encodeReceipt(receipt))) {
      const b64 = toBase64(part);
      if (ch.isWritableWithResponse) await ch.writeWithResponse(b64);
      else await ch.writeWithoutResponse(b64);
    }
  } finally {
    await device.cancelConnection().catch(() => undefined);
  }
}
