// English names for common shop words (same list as the backend's utils/english.rs).
const EN: Record<string, string> = {
  cheeni: 'sugar', chini: 'sugar', chawal: 'rice', tukda: 'broken', tel: 'oil', aata: 'wheat flour', atta: 'wheat flour',
  daal: 'dal', dal: 'dal', namak: 'salt', doodh: 'milk', anda: 'eggs', ande: 'eggs', sabun: 'soap', chai: 'tea', patti: 'leaves',
  pyaaz: 'onion', pyaz: 'onion', aloo: 'potato', aaloo: 'potato', tamatar: 'tomato', kela: 'banana', kele: 'bananas', aam: 'mango',
  seb: 'apple', dalchini: 'cinnamon', daalchini: 'cinnamon', ilayachi: 'cardamom', elaichi: 'cardamom', laung: 'clove',
  jeera: 'cumin', haldi: 'turmeric', mirch: 'chilli', dhaniya: 'coriander', besan: 'gram flour', suji: 'semolina', sooji: 'semolina',
  maida: 'refined flour', dahi: 'curd', makhan: 'butter', mithai: 'sweets', machis: 'matchbox', agarbatti: 'incense sticks',
  kala: 'black', gud: 'jaggery', shakkar: 'sugar', sarson: 'mustard', chana: 'chickpeas', rajma: 'kidney beans',
};

export function itemEnglish(name: string): string {
  return name.split(/\s+/).map((w) => EN[w.toLowerCase()] ?? w).join(' ');
}
