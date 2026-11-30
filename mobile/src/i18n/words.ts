// Hinglish word → Devanagari spelling, for showing the app's own text in an Indian script.
// "Same words, different script": the words are NOT translated, only written differently.
// Words not listed (names, numbers, ₹ amounts) are shown as they are.
export const WORDS: Record<string, string> = {
  // everyday words
  aa: 'आ', aaj: 'आज', aane: 'आने', aap: 'आप', aapka: 'आपका', aapke: 'आपके', aapne: 'आपने', aaya: 'आया', aayi: 'आई', aage: 'आगे', abhi: 'अभी',
  aur: 'और', awaaz: 'आवाज़', baad: 'बाद', baaki: 'बाकी', badal: 'बदल', badalne: 'बदलने', badla: 'बदला', badle: 'बदले', badliye: 'बदलिए',
  badho: 'बढ़ो', band: 'बंद', bas: 'बस', bata: 'बता', batana: 'बताना', bhare: 'भरे', bhariye: 'भरिए', bharo: 'भरो', bheed: 'भीड़', bhej: 'भेज',
  bhejo: 'भेजो', bhool: 'भूल', bika: 'बिका', bikri: 'बिक्री', bikta: 'बिकता', bina: 'बिना', bolkar: 'बोलकर', bolo: 'बोलो', boliye: 'बोलिए',
  bolne: 'बोलने', bolte: 'बोलते', bulane: 'बुलाने', chahiye: 'चाहिए', chalta: 'चलता', chalega: 'चलेगा', chalu: 'चालू', cheez: 'चीज़',
  chhod: 'छोड़', chhodiye: 'छोड़िए', chhodo: 'छोड़ो', chuna: 'चुना', chuki: 'चुकी', chun: 'चुन', daam: 'दाम', dabakar: 'दबाकर', dabate: 'दबाते',
  dabaye: 'दबाए', dabaiye: 'दबाइए', dekhein: 'देखें', dekho: 'देखो', dekhiye: 'देखिए', dhoondh: 'ढूँढ', dhoondho: 'ढूँढो', dhyan: 'ध्यान',
  dilana: 'दिलाना', dilane: 'दिलाने', din: 'दिन', diya: 'दिया', diye: 'दिए', do: 'दो', dobara: 'दोबारा', dukaan: 'दुकान', dunga: 'दूँगा',
  ek: 'एक', galat: 'गलत', gaya: 'गया', gaye: 'गए', haan: 'हाँ', hafta: 'हफ़्ता', hafte: 'हफ़्ते', hai: 'है', hain: 'हैं', har: 'हर', hi: 'ही',
  hisaab: 'हिसाब', ho: 'हो', hone: 'होने', hoon: 'हूँ', hua: 'हुआ', ilaaka: 'इलाका', is: 'इस', itna: 'इतना', jab: 'जब', jaisa: 'जैसा',
  jao: 'जाओ', jayenge: 'जाएँगे', ji: 'जी', jo: 'जो', jud: 'जुड़', ka: 'का', kaha: 'कहा', kahiye: 'कहिए', kal: 'कल', kam: 'कम', karega: 'करेगा',
  karke: 'करके', karna: 'करना', karo: 'करो', ke: 'के', khata: 'खाता', kharcha: 'खर्चा', khula: 'खुला', kholne: 'खोलने', kholo: 'खोलो', ki: 'की',
  kijiye: 'कीजिए', kis: 'किस', kisi: 'किसी', kitna: 'कितना', kitne: 'कितने', ko: 'को', koi: 'कोई', koshish: 'कोशिश', kuch: 'कुछ', kul: 'कुल',
  kya: 'क्या', liye: 'लिए', likh: 'लिख', likhenge: 'लिखेंगे', likhiye: 'लिखिए', likhun: 'लिखूँ', log: 'लोग', maaf: 'माफ़', maal: 'माल',
  mahina: 'महीना', main: 'मैं', mangaiye: 'मँगाइए', mein: 'में', mitakar: 'मिटाकर', naam: 'नाम', naya: 'नया', nahi: 'नहीं', ne: 'ने', paaye: 'पाए',
  par: 'पर', pata: 'पता', pehle: 'पहले', pehli: 'पहली', phir: 'फिर', pichhle: 'पिछले', pichhli: 'पिछली', raha: 'रहा', rakh: 'रख', rakhiye: 'रखिए',
  rakhkar: 'रखकर', rakhunga: 'रखूँगा', rehne: 'रहने', roz: 'रोज़', rupaye: 'रुपये', saaf: 'साफ़', saara: 'सारा', sab: 'सब', sabse: 'सबसे',
  sahi: 'सही', samay: 'समय', samajh: 'समझ', samjhega: 'समझेगा', se: 'से', seekh: 'सीख', seekhe: 'सीखे', sirf: 'सिर्फ़', sunai: 'सुनाई',
  sun: 'सुन', suna: 'सुना', sunega: 'सुनेगा', tab: 'तब', tarikh: 'तारीख', tha: 'था', theek: 'ठीक', toh: 'तो', type: 'टाइप', vaakya: 'वाक्य',
  wahi: 'वही', wapsi: 'वापसी', ya: 'या', yaad: 'याद', ye: 'ये', zaroori: 'ज़रूरी', zyada: 'ज़्यादा', diya_gaya: 'दिया गया', gaya_hai: 'गया है',
  shabd: 'शब्द', samjh: 'समझ', pakka: 'पक्का', kare: 'करे', karen: 'करें', chahte: 'चाहते', hisab: 'हिसाब', jitna: 'जितना', nikal: 'निकल',
  shuru: 'शुरू', khatam: 'ख़त्म', aakhri: 'आख़िरी', bhasha: 'भाषा', lipi: 'लिपि', jaankari: 'जानकारी', dukaandar: 'दुकानदार', prakar: 'प्रकार',
  kis_prakar: 'किस प्रकार', mangao: 'मँगाओ', daaliye: 'डालिए', daalein: 'डालें', ankon: 'अंकों', wala: 'वाला', wali: 'वाली',
  // shop words
  udhaar: 'उधार', chawal: 'चावल', tel: 'तेल', cheeni: 'चीनी', namak: 'नमक', doodh: 'दूध', anda: 'अंडा', sabun: 'साबुन', aata: 'आटा', daal: 'दाल',
  kirana: 'किराना', dawai: 'दवाई', kitab: 'किताब', sabzi: 'सब्ज़ी', phal: 'फल', mithai: 'मिठाई', dairy: 'डेयरी', bakery: 'बेकरी',
  // English words people use in Hindi (written as they sound)
  bill: 'बिल', bluetooth: 'ब्लूटूथ', cash: 'कैश', check: 'चेक', closing: 'क्लोज़िंग', data: 'डेटा', demo: 'डेमो', device: 'डिवाइस',
  download: 'डाउनलोड', dozen: 'दर्जन', english: 'इंग्लिश', entry: 'एंट्री', entries: 'एंट्रीज़', gram: 'ग्राम', hindi: 'हिंदी',
  internet: 'इंटरनेट', kilo: 'किलो', letters: 'लेटर्स', litre: 'लीटर', mic: 'माइक', ml: 'एमएल', mobile: 'मोबाइल', model: 'मॉडल',
  number: 'नंबर', online: 'ऑनलाइन', offline: 'ऑफ़लाइन', otp: 'ओटीपी', code: 'कोड', packet: 'पैकेट', payment: 'पेमेंट', pdf: 'पीडीएफ़',
  piece: 'पीस', print: 'प्रिंट', printer: 'प्रिंटर', rate: 'रेट', reset: 'रीसेट', save: 'सेव', server: 'सर्वर', settings: 'सेटिंग्स',
  sign: 'साइन', in: 'इन', out: 'आउट', sms: 'एसएमएस', speech: 'स्पीच', stock: 'स्टॉक', unit: 'यूनिट', upi: 'यूपीआई', whatsapp: 'व्हाट्सऐप',
  shop: 'शॉप', address: 'एड्रेस', profile: 'प्रोफ़ाइल', fancy: 'फ़ैंसी', gifts: 'गिफ़्ट्स', books: 'बुक्स', stationery: 'स्टेशनरी',
  pharmacy: 'फ़ार्मेसी', hardware: 'हार्डवेयर', other: 'अन्य', fruits: 'फ्रूट्स', vegetables: 'वेजिटेबल्स', voice: 'वॉइस', note: 'नोट',
  wake: 'वेक', word: 'वर्ड', silent: 'साइलेंट', verified: 'वेरिफ़ाइड', bolo_: 'बोलो', munimji: 'मुनीमजी', aam: 'आम', kela: 'केला',
  continue: 'कंटिन्यू', send: 'सेंड', next: 'नेक्स्ट', ok: 'ओके', change: 'चेंज', language: 'लैंग्वेज', logout: 'लॉगआउट',
  pack: 'पैक', pcs: 'पीस', kg: 'किलो', l: 'लीटर', g: 'ग्राम',
};
