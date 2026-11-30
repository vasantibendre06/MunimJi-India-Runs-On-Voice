// Web build: no scheduled phone notifications; the rate card still appears on the first open each day.
export async function scheduleDailyRateReminder(): Promise<boolean> {
  return false;
}
