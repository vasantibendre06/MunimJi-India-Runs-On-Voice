// 9 AM daily phone notification: "Aaj ke rate check kijiye" (works even when the app is closed).
// expo-notifications needs native code that only exists in builds made after it was added, so it is
// loaded lazily: on an older installed build this silently does nothing instead of crashing Home.
import { requireOptionalNativeModule } from 'expo-modules-core';

const ID = 'munimji-daily-rates';

type NotificationsModule = typeof import('expo-notifications');

function loadNotifications(): NotificationsModule | null {
  if (!requireOptionalNativeModule('ExpoPushTokenManager')) return null; // not in this build yet
  try {
    // eslint-disable-next-line @typescript-eslint/no-require-imports
    return require('expo-notifications') as NotificationsModule;
  } catch {
    return null;
  }
}

export async function scheduleDailyRateReminder(): Promise<boolean> {
  const Notifications = loadNotifications();
  if (!Notifications) return false;
  const perm = await Notifications.getPermissionsAsync();
  const granted = perm.granted || (await Notifications.requestPermissionsAsync()).granted;
  if (!granted) return false;
  const existing = await Notifications.getAllScheduledNotificationsAsync();
  if (existing.some((n) => n.identifier === ID)) return true;
  await Notifications.scheduleNotificationAsync({
    identifier: ID,
    content: { title: 'MunimJi: aaj ke rate', body: 'Dukaan kholte hi rate check kar lijiye — koi badla ho to boliye.' },
    trigger: { type: Notifications.SchedulableTriggerInputTypes.DAILY, hour: 9, minute: 0 },
  });
  return true;
}
