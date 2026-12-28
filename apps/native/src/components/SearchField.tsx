import { useState } from "react";
import { StyleSheet, TextInput, View } from "react-native";

import { radius, type, useColors } from "@/lib/theme";

import { Icon } from "./Icon";
import { IconButton } from "./IconButton";

interface Props {
  value: string;
  onChangeText: (text: string) => void;
  placeholder?: string;
  /** The member pressed search on the keyboard. */
  onSubmit?: () => void;
  autoFocus?: boolean;
}

/** A search box with a cross to empty it. The border lights up while it has focus. */
export function SearchField({ value, onChangeText, placeholder = "Search songs, artists, playlists", onSubmit, autoFocus }: Props) {
  const color = useColors();
  const [focused, setFocused] = useState(false);
  const lit = focused || value !== "";
  return (
    <View style={[styles.field, { backgroundColor: "#FFFFFF12", borderColor: lit ? color.accent : "transparent" }]}>
      <Icon name="search" size={18} color={lit ? color.accent : "#FFFFFF80"} />
      <TextInput
        accessibilityLabel={placeholder}
        autoCapitalize="none"
        autoCorrect={false}
        autoFocus={autoFocus}
        onBlur={() => setFocused(false)}
        onChangeText={onChangeText}
        onFocus={() => setFocused(true)}
        onSubmitEditing={onSubmit}
        placeholder={placeholder}
        placeholderTextColor="#FFFFFF80"
        returnKeyType="search"
        selectionColor={color.accent}
        style={[styles.input, { color: color.text }]}
        value={value}
      />
      {value !== "" && <IconButton icon="x-circle" label="Clear the search" onPress={() => onChangeText("")} size={32} />}
    </View>
  );
}

const styles = StyleSheet.create({
  field: {
    flexDirection: "row",
    alignItems: "center",
    gap: 10,
    height: 48,
    borderRadius: radius.m,
    borderWidth: 1.5,
    paddingLeft: 14,
    paddingRight: 6,
  },
  input: { flex: 1, ...type.body, lineHeight: undefined, paddingVertical: 0 },
});
