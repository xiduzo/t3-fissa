// Where the screens before a party send the member.

import { router } from "expo-router";

/**
 * Into the party the member has just started or joined. With screens below
 * this one, home is at the bottom and sends a member who is in a party on.
 */
export function toParty(): void {
  if (router.canDismiss()) {
    router.dismissAll();
  } else {
    router.replace("/party");
  }
}

/** Back one screen, or home when this is the first screen (an invite link opened the app). */
export function goBack(): void {
  if (router.canGoBack()) {
    router.back();
  } else {
    router.replace("/");
  }
}
