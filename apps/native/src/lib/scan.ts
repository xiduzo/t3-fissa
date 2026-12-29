import { useEffect, useRef, useState } from "react";
import { Platform } from "react-native";

type Listening = { remove: () => void };

function cancelled(error: unknown): boolean {
  return error instanceof Error && /cancel/i.test(error.message);
}

/**
 * The system's own code scanner: VisionKit's on iOS, Google's on Android.
 * `scan` opens it and `onText` gets what the first QR code says. `problem` says
 * why it did not open. Closing the scanner without a code is not a problem.
 *
 * The camera module is loaded when `scan` runs, so a build without it still
 * opens the screen and only the scanner is missing.
 */
export function useScanner(onText: (text: string) => void) {
  const [problem, setProblem] = useState<string | null>(null);
  const listening = useRef<Listening | null>(null);

  useEffect(
    () => () => {
      listening.current?.remove();
      listening.current = null;
    },
    [],
  );

  const scan = async () => {
    setProblem(null);
    try {
      const { Camera, CameraView } = await import("expo-camera");
      if (!CameraView.isModernBarcodeScannerAvailable) {
        setProblem("This phone has no code scanner. Paste the invite instead.");
        return;
      }
      if (Platform.OS === "ios") {
        const { granted } = await Camera.requestCameraPermissionsAsync();
        if (!granted) {
          setProblem(
            "Fissa may not use the camera. Allow it in Settings, or paste the invite.",
          );
          return;
        }
      }
      listening.current?.remove();
      listening.current = CameraView.onModernBarcodeScanned(({ data }) => {
        listening.current?.remove();
        listening.current = null;
        if (Platform.OS === "ios") {
          CameraView.dismissScanner().catch(() => undefined);
        }
        onText(data);
      });
      await CameraView.launchScanner({ barcodeTypes: ["qr"] });
    } catch (error) {
      if (!cancelled(error)) {
        setProblem("The scanner didn't open. Paste the invite instead.");
      }
    }
  };

  return { scan, problem, clear: () => setProblem(null) };
}
