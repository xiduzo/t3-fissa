// The website (apps/site) and the pages of it the app links to.

import * as WebBrowser from "expo-web-browser";
import { Linking } from "react-native";

/**
 * Where the website is, without a slash at the end. The default is the
 * GitHub project site. Set EXPO_PUBLIC_SITE when the site moves.
 */
export const site = (process.env.EXPO_PUBLIC_SITE || "https://xiduzo.github.io/t3-fissa").replace(/\/+$/, "");

/** The end-user agreement. Spotify's Developer Terms ask the app to show it. */
export const termsPage = `${site}/terms`;

/** The privacy policy. It has to be shown before a member connects Spotify. */
export const privacyPage = `${site}/privacy`;

/** Shows a page on top of the app, or in the phone's browser when that fails. */
export function openPage(address: string): void {
  WebBrowser.openBrowserAsync(address).catch(() => Linking.openURL(address).catch(() => undefined));
}
