import { PixelRatio, StyleSheet, View } from "react-native";
import { encode } from "uqr";

/** The empty edge a scanner needs around a code, in modules. */
const QUIET = 4;

type Run = { dark: boolean; length: number };

/** A row of modules as stretches of one colour, so a row is a few views. */
function runsOf(row: boolean[]): Run[] {
  const runs: Run[] = [];
  for (const dark of row) {
    const last = runs.at(-1);
    if (last !== undefined && last.dark === dark) {
      last.length += 1;
    } else {
      runs.push({ dark, length: 1 });
    }
  }
  return runs;
}

type Props = {
  /** What the code says. */
  value: string;
  /** The most room it may take, in points. It is drawn a little smaller so every module is whole pixels. */
  size: number;
  /** What a screen reader says for it. */
  label: string;
};

/**
 * A QR code. Always black on white, whatever the theme: that is what a camera
 * reads best.
 */
export function QrCode({ value, size, label }: Props) {
  const rows = encode(value, { ecc: "M", border: QUIET }).data;
  const density = PixelRatio.get();
  const cell = Math.max(1, Math.floor((size * density) / rows.length)) / density;
  return (
    <View
      accessibilityLabel={label}
      accessibilityRole="image"
      accessible
      style={[styles.code, { width: cell * rows.length }]}
    >
      {rows.map((row, y) => (
        <View key={y} style={[styles.row, { height: cell }]}>
          {runsOf(row).map((run, x) => (
            <View
              key={x}
              style={[run.dark && styles.dark, { width: cell * run.length }]}
            />
          ))}
        </View>
      ))}
    </View>
  );
}

const styles = StyleSheet.create({
  code: { backgroundColor: "#FFFFFF" },
  row: { flexDirection: "row" },
  dark: { backgroundColor: "#000000" },
});
