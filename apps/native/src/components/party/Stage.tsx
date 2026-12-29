import type { View as PartyView } from "fissa-node";

import { EmptyState } from "@/components/EmptyState";
import { NowPlaying } from "@/components/NowPlaying";
import { personName } from "@/lib/format";

interface Props {
  party: PartyView;
  /** Width of the cover of what plays. */
  cover: number;
  layout?: "card" | "stack";
  onAdd: () => void;
  onPlaylists: () => void;
  /** Opens the screen to choose a speaker. */
  onSpeaker: () => void;
  /** Signs in to Spotify again, as a device that plays. */
  onSignIn: () => void;
  /** Starts playing from this device again. */
  onRetry: () => void;
}

/**
 * What plays now. When the music stopped it says why and who can start it
 * again; when the queue is empty it asks for the first song.
 */
export function Stage({ party, cover, layout, onAdd, onPlaylists, onSpeaker, onSignIn, onRetry }: Props) {
  const why = party.playerStopped;

  // This device played the music and had to stop. The node says why in a
  // sentence, not a code, so this reads the sentence.
  if (why !== null) {
    if (why.includes("sign-in")) {
      return (
        <EmptyState
          action={{ title: "Sign in to Spotify", onPress: onSignIn }}
          body="Spotify signed you out. Sign in again and the queue plays on. The queue is safe."
          boxed
          icon="volume-x"
          title="The music stopped"
          tone="problem"
        />
      );
    }
    if (why.includes("device")) {
      return (
        <EmptyState
          action={{ title: "Choose a speaker", onPress: onSpeaker }}
          body="Spotify has no speaker to play on. Open Spotify on the speaker, then choose it here. The queue is safe."
          boxed
          icon="volume-x"
          title="The music stopped"
          tone="problem"
        />
      );
    }
    // Spotify answers 403 for an account without Premium, and for a speaker
    // that takes no commands from apps. Its answer says which.
    const body = /premium/i.test(why)
      ? "Spotify only lets apps play music for Premium accounts. The account on this phone isn't one. The queue is safe."
      : why.includes("refused")
        ? "Spotify turned this phone away. Some speakers can't be controlled by apps: try another one. The queue is safe."
        : why.includes("reach")
        ? "This phone can't reach Spotify. The queue is safe."
        : "This phone stopped playing. The queue is safe.";
    return (
      <EmptyState
        action={{ title: "Try again", onPress: onRetry }}
        body={body}
        boxed
        icon="volume-x"
        secondary={{ title: "Choose a speaker", onPress: onSpeaker }}
        title="The music stopped"
        tone="problem"
      />
    );
  }

  // Songs wait and no device plays them.
  if (party.nowPlaying === null && party.queue.length > 0 && !party.iAmThePlayer) {
    if (party.isHost) {
      return (
        <EmptyState
          action={{ title: "Choose a speaker", onPress: onSpeaker }}
          body="Your phone plays the music for this room. Choose a speaker and the queue starts."
          boxed
          icon="volume-x"
          title="No music yet"
        />
      );
    }
    const host = personName(party.host?.name ?? "");
    return (
      <EmptyState
        body={`${host}'s phone plays the music and it isn't playing now. The queue is safe. Only ${host} can start it again.`}
        boxed
        icon="volume-x"
        title="The music stopped"
      />
    );
  }

  const playing = party.nowPlaying;
  return (
    <NowPlaying
      addedByName={playing === null ? undefined : playing.addedByMe ? "you" : personName(playing.addedByName)}
      cover={cover}
      emptyAction={party.ending === null ? { title: "Add a song", onPress: onAdd, icon: "plus" } : undefined}
      emptySecondary={party.ending === null ? { title: "Fill from a playlist", onPress: onPlaylists } : undefined}
      layout={layout}
      playing={playing}
      waiting={party.queue.length}
    />
  );
}
