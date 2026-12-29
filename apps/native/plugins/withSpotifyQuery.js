// Lets the Android app ask whether the Spotify app is on the phone. Since
// Android 11 an app sees only the other apps its manifest names in <queries>.
// The app asks to choose between Spotify's two link texts: "OPEN SPOTIFY" and
// "GET SPOTIFY FREE" (src/components/SpotifyLink.tsx). The iOS side of this
// is `LSApplicationQueriesSchemes` in app.json.

const { withAndroidManifest } = require("expo/config-plugins");

const PACKAGE = "com.spotify.music";

module.exports = function withSpotifyQuery(config) {
  return withAndroidManifest(config, (mod) => {
    const manifest = mod.modResults.manifest;
    manifest.queries ??= [];
    if (manifest.queries.length === 0) {
      manifest.queries.push({});
    }
    const queries = manifest.queries[0];
    queries.package ??= [];
    if (!queries.package.some((each) => each.$["android:name"] === PACKAGE)) {
      queries.package.push({ $: { "android:name": PACKAGE } });
    }
    queries.intent ??= [];
    const asks = queries.intent.some((intent) =>
      (intent.data ?? []).some((data) => data.$["android:scheme"] === "spotify"),
    );
    if (!asks) {
      queries.intent.push({
        action: [{ $: { "android:name": "android.intent.action.VIEW" } }],
        data: [{ $: { "android:scheme": "spotify" } }],
      });
    }
    return mod;
  });
};
