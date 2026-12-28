import { router } from "expo-router";
import * as fissa from "fissa-node";
import { useEffect, useState } from "react";
import { FlatList, Pressable, StyleSheet, Text, TextInput, View } from "react-native";
import { SafeAreaView } from "react-native-safe-area-context";

import { Button } from "@/components/Button";
import { Cover } from "@/components/Cover";
import { act, reason, useParty } from "@/lib/party";
import { signIn } from "@/lib/spotify";
import { type Colors, space, useColors, useStyles } from "@/lib/theme";

/** Wait this long after the last key before asking Spotify. */
const PAUSE_MS = 350;

export default function Search() {
  const party = useParty();
  const styles = useStyles(themed);
  const color = useColors();
  const [query, setQuery] = useState("");
  const [found, setFound] = useState<fissa.Track[]>([]);
  const [added, setAdded] = useState<ReadonlySet<string>>(new Set());
  const [problem, setProblem] = useState<string | null>(null);
  const signedIn = party?.signedIn ?? false;

  useEffect(() => {
    const asked = query.trim();
    if (!signedIn || asked === "") {
      setFound([]);
      return;
    }
    let current = true;
    const pause = setTimeout(() => {
      fissa
        .search(asked)
        .then((tracks) => {
          if (current) {
            setFound(tracks);
            setProblem(null);
          }
        })
        .catch((error: unknown) => {
          if (current) {
            setProblem(reason(error));
          }
        });
    }, PAUSE_MS);
    return () => {
      current = false;
      clearTimeout(pause);
    };
  }, [query, signedIn]);

  const add = (track: fissa.Track) => {
    setAdded((before) => new Set(before).add(track.id));
    act(() => fissa.add(track)).catch((error: unknown) => {
      setProblem(reason(error));
      setAdded((before) => {
        const after = new Set(before);
        after.delete(track.id);
        return after;
      });
    });
  };

  return (
    <SafeAreaView style={styles.screen}>
      <View style={styles.top}>
        <Text accessibilityRole="header" style={styles.title}>
          Add tracks
        </Text>
        <Button title="Done" kind="quiet" onPress={() => router.back()} />
      </View>

      {signedIn ? (
        <>
          <TextInput
            accessibilityLabel="Search Spotify"
            autoCorrect={false}
            autoFocus
            onChangeText={setQuery}
            placeholder="Search Spotify"
            placeholderTextColor={color.muted}
            returnKeyType="search"
            style={styles.input}
            value={query}
          />
          {problem !== null && <Text style={styles.problem}>{problem}</Text>}
          <FlatList
            data={found}
            keyboardShouldPersistTaps="handled"
            keyExtractor={(track) => track.id}
            renderItem={({ item }) => {
              const done = added.has(item.id);
              return (
                <Pressable
                  accessibilityLabel={`Add ${item.name} by ${item.artists.join(", ")}`}
                  accessibilityRole="button"
                  accessibilityState={{ disabled: done }}
                  disabled={done}
                  onPress={() => add(item)}
                  style={styles.row}
                >
                  <Cover uri={item.image} size={48} />
                  <View style={styles.text}>
                    <Text numberOfLines={1} style={styles.name}>
                      {item.name}
                    </Text>
                    <Text numberOfLines={1} style={styles.artists}>
                      {item.artists.join(", ")}
                    </Text>
                  </View>
                  <Text style={[styles.add, done && styles.added]}>{done ? "Added" : "Add"}</Text>
                </Pressable>
              );
            }}
          />
        </>
      ) : (
        <View style={styles.signIn}>
          <Text style={styles.lead}>Sign in to Spotify to search for tracks.</Text>
          <Button
            title="Sign in to Spotify"
            onPress={() => {
              signIn(false).catch((error: unknown) => setProblem(reason(error)));
            }}
          />
          {problem !== null && <Text style={styles.problem}>{problem}</Text>}
        </View>
      )}
    </SafeAreaView>
  );
}

const themed = (color: Colors) =>
  StyleSheet.create({
    screen: {
      flex: 1,
      backgroundColor: color.background,
      paddingHorizontal: space.m,
      width: "100%",
      maxWidth: 720,
      alignSelf: "center",
    },
    top: {
      flexDirection: "row",
      alignItems: "center",
      justifyContent: "space-between",
      paddingVertical: space.m,
    },
    title: { color: color.text, fontSize: 24, fontWeight: "700" },
    input: {
      minHeight: 52,
      borderRadius: 14,
      paddingHorizontal: space.m,
      backgroundColor: color.surface,
      borderColor: color.line,
      borderWidth: 1,
      color: color.text,
      fontSize: 16,
      marginBottom: space.s,
    },
    row: { flexDirection: "row", alignItems: "center", gap: space.s, paddingVertical: space.s },
    text: { flex: 1, gap: 2, marginLeft: space.xs },
    name: { color: color.text, fontSize: 16, fontWeight: "600" },
    artists: { color: color.muted, fontSize: 14 },
    add: { color: color.accent, fontSize: 15, fontWeight: "700", paddingHorizontal: space.s },
    added: { color: color.muted },
    signIn: { gap: space.m, paddingTop: space.l },
    lead: { color: color.muted, fontSize: 17, lineHeight: 25 },
    problem: { color: color.problem, fontSize: 15, lineHeight: 22, paddingVertical: space.s },
  });
