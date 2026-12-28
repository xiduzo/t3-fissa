import { useState } from "react";
import { StyleSheet, TextInput, type TextInputProps, View } from "react-native";

import { Text } from "@/components/Text";
import { font, radius, space, useColors } from "@/lib/theme";

interface Props {
  /** Shown above the field, and read out for it. */
  label: string;
  value: string;
  onChangeText: (text: string) => void;
  placeholder?: string;
  /** The member pressed the return key. */
  onSubmit?: () => void;
  autoFocus?: boolean;
  autoCapitalize?: TextInputProps["autoCapitalize"];
  returnKeyType?: TextInputProps["returnKeyType"];
  maxLength?: number;
}

/** A labelled text field. The border lights up while it has focus or holds text. */
export function Field({
  label,
  value,
  onChangeText,
  placeholder,
  onSubmit,
  autoFocus,
  autoCapitalize = "none",
  returnKeyType = "done",
  maxLength,
}: Props) {
  const color = useColors();
  const [focused, setFocused] = useState(false);
  const lit = focused || value !== "";
  return (
    <View style={styles.field}>
      <Text variant="overline" tone="faint">
        {label}
      </Text>
      <TextInput
        accessibilityLabel={label}
        autoCapitalize={autoCapitalize}
        autoCorrect={false}
        autoFocus={autoFocus}
        maxLength={maxLength}
        onBlur={() => setFocused(false)}
        onChangeText={onChangeText}
        onFocus={() => setFocused(true)}
        onSubmitEditing={onSubmit}
        placeholder={placeholder}
        placeholderTextColor={color.faint}
        returnKeyType={returnKeyType}
        selectionColor={color.accent}
        style={[
          styles.input,
          {
            color: color.text,
            backgroundColor: color.raised,
            borderColor: lit ? color.accent : color.line,
          },
        ]}
        value={value}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  field: { gap: space.s },
  input: {
    minHeight: 52,
    borderRadius: radius.m,
    borderWidth: 1.5,
    paddingHorizontal: space.m,
    paddingVertical: 12,
    fontFamily: font.bold,
    fontSize: 17,
  },
});
