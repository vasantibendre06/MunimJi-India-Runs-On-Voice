// Tiny charts drawn with Views (no chart library): stacked daily bars, horizontal ranked bars, stat tiles.
import { StyleSheet, Text, View } from 'react-native';

import { T } from './ui';
import { colors, font, radius, rupees, space } from '@/theme';

export function StatTile({ label, value, color }: { label: string; value: number; color?: string }) {
  return (
    <View style={styles.tile}>
      <T style={styles.tileLabel}>{label}</T>
      <Text style={[styles.tileValue, color ? { color } : null]}>{rupees(value)}</Text>
    </View>
  );
}

export interface StackPart {
  value: number;
  color: string;
}

/** Vertical stacked bars, one per day (e.g. UPI / cash / udhaar). */
export function StackedBars({ bars, height = 120 }: { bars: { label: string; parts: StackPart[] }[]; height?: number }) {
  const max = Math.max(1, ...bars.map((b) => b.parts.reduce((s, p) => s + p.value, 0)));
  return (
    <View style={[styles.stackRow, { height: height + 18 }]}>
      {bars.map((b) => (
        <View key={b.label} style={styles.stackCol}>
          <View style={{ height, justifyContent: 'flex-end', width: '100%' }}>
            {b.parts.map((p, i) => (
              <View key={i} style={{ height: (p.value / max) * height, backgroundColor: p.color, width: '100%' }} />
            ))}
          </View>
          <T style={styles.stackLabel}>{b.label}</T>
        </View>
      ))}
    </View>
  );
}

/** Horizontal bars with a label and a value (top items, busy hours). */
export function RankedBars({ rows, format = (n) => String(n) }: { rows: { label: string; value: number }[]; format?: (n: number) => string }) {
  const max = Math.max(1, ...rows.map((r) => r.value));
  return (
    <View style={{ gap: space.sm }}>
      {rows.map((r) => (
        <View key={r.label} style={{ gap: 2 }}>
          <View style={styles.rankHead}>
            <T style={styles.rankLabel}>{r.label}</T>
            <Text style={styles.rankValue}>{format(r.value)}</Text>
          </View>
          <View style={styles.track}>
            <View style={[styles.fill, { width: `${(r.value / max) * 100}%` }]} />
          </View>
        </View>
      ))}
    </View>
  );
}

export function Legend({ items }: { items: { label: string; color: string }[] }) {
  return (
    <View style={{ flexDirection: 'row', gap: space.md, flexWrap: 'wrap' }}>
      {items.map((i) => (
        <View key={i.label} style={{ flexDirection: 'row', alignItems: 'center', gap: 4 }}>
          <View style={{ width: 12, height: 12, borderRadius: 3, backgroundColor: i.color }} />
          <T style={{ fontSize: font.small, color: colors.muted }}>{i.label}</T>
        </View>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  tile: { flexGrow: 1, flexBasis: '45%', backgroundColor: colors.card, borderRadius: radius.md, padding: space.md, borderWidth: 1, borderColor: colors.border },
  tileLabel: { fontSize: font.small, color: colors.muted },
  tileValue: { fontSize: font.large, fontWeight: '800', color: colors.text },
  stackRow: { flexDirection: 'row', alignItems: 'flex-end', gap: 3 },
  stackCol: { flex: 1, alignItems: 'center' },
  stackLabel: { fontSize: 10, color: colors.muted, marginTop: 2 },
  rankHead: { flexDirection: 'row', justifyContent: 'space-between' },
  rankLabel: { fontSize: font.body, color: colors.text },
  rankValue: { fontSize: font.body, color: colors.muted, fontWeight: '700' },
  track: { height: 10, backgroundColor: colors.bg, borderRadius: 5, overflow: 'hidden' },
  fill: { height: 10, backgroundColor: colors.primary, borderRadius: 5 },
});
