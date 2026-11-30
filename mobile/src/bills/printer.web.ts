// Web build: browsers can't talk to Bluetooth thermal printers here, so printing uses the PDF / print
// dialog instead (bills/deliver.ts → shareBillPdf). Same exports as printer.ts.
export interface PrinterInfo {
  id: string;
  name: string;
}

const UNSUPPORTED = 'Browser mein Bluetooth printer nahi chalta — "PDF" button se print kijiye.';

export async function scanPrinters(): Promise<PrinterInfo[]> {
  throw new Error(UNSUPPORTED);
}

export async function savePrinter(_p: PrinterInfo): Promise<void> {}

export async function savedPrinter(): Promise<PrinterInfo | null> {
  return null;
}

export async function printReceipt(_receipt: string): Promise<void> {
  throw new Error(UNSUPPORTED);
}
