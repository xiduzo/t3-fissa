import { StyleSheet, Text, View } from "react-native";
import { SafeAreaView } from "react-native-safe-area-context";

export default function Home() {
  return (
    <SafeAreaView style={styles.screen}>
      <View style={styles.body}>
        <Text style={styles.title}>Fissa</Text>
        <Text style={styles.note}>
          The rebuild starts here. No party can be hosted or joined yet.
        </Text>
      </View>
    </SafeAreaView>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1, backgroundColor: "#050505" },
  body: { flex: 1, justifyContent: "center", padding: 24, gap: 12 },
  title: { color: "#ffffff", fontSize: 40, fontWeight: "700" },
  note: { color: "#a3a3a3", fontSize: 16, lineHeight: 24, maxWidth: 420 },
});
