// Expo config plugin: copies the Porcupine keyword file (assets/wakeword/munimji_android.ppn) into
// android/app/src/main/assets so PorcupineManager.fromKeywordPaths can find it. No-op if missing.
const fs = require('fs');
const path = require('path');
const { withDangerousMod } = require('expo/config-plugins');

const FILE = 'munimji_android.ppn';

module.exports = function withWakewordAsset(config) {
  return withDangerousMod(config, [
    'android',
    async (cfg) => {
      const src = path.join(cfg.modRequest.projectRoot, 'assets', 'wakeword', FILE);
      if (!fs.existsSync(src)) {
        console.warn(`[withWakewordAsset] ${src} not found — "MunimJi" wake word will be off.`);
        return cfg;
      }
      const destDir = path.join(cfg.modRequest.platformProjectRoot, 'app', 'src', 'main', 'assets');
      fs.mkdirSync(destDir, { recursive: true });
      fs.copyFileSync(src, path.join(destDir, FILE));
      return cfg;
    },
  ]);
};
