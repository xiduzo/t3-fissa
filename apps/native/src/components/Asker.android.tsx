import { AlertDialog, Host, Text, TextButton } from "@expo/ui/jetpack-compose";

import { useQuestion } from "@/lib/ask";
import { useColors } from "@/lib/theme";

/**
 * Draws the question that `ask` put, as a Material dialog. One of these is in
 * the root layout.
 */
export function Asker() {
  const question = useQuestion();
  const color = useColors();
  if (question === null) return null;
  return (
    <Host colorScheme="dark" matchContents seedColor={color.accent}>
      <AlertDialog onDismissRequest={() => question.answer(false)}>
        <AlertDialog.Title>
          <Text style={{ typography: "headlineSmall" }}>{question.title}</Text>
        </AlertDialog.Title>
        {question.body !== undefined && (
          <AlertDialog.Text>
            <Text style={{ typography: "bodyMedium" }}>{question.body}</Text>
          </AlertDialog.Text>
        )}
        <AlertDialog.ConfirmButton>
          <TextButton onClick={() => question.answer(true)}>
            <Text color={question.destructive === true ? color.problem : undefined}>{question.yes}</Text>
          </TextButton>
        </AlertDialog.ConfirmButton>
        {question.no !== undefined && (
          <AlertDialog.DismissButton>
            <TextButton onClick={() => question.answer(false)}>
              <Text>{question.no}</Text>
            </TextButton>
          </AlertDialog.DismissButton>
        )}
      </AlertDialog>
    </Host>
  );
}
