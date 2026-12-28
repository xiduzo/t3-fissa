// Words the people, rules, wrap-up and recap screens share.

const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"] as const;
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"] as const;

/** A count with its noun: "1 song", "3 songs". */
export function count(amount: number, one: string, many = `${one}s`): string {
  return `${amount} ${amount === 1 ? one : many}`;
}

/** A score with its sign: "+5", "0", "−2". */
export function signed(score: number): string {
  if (score > 0) return `+${score}`;
  return score < 0 ? `−${-score}` : "0";
}

/** A day: "Sat 27 Dec". */
export function dayOf(atMs: number): string {
  const at = new Date(atMs);
  return `${DAYS[at.getDay()]} ${at.getDate()} ${MONTHS[at.getMonth()]}`;
}

/** What leaves the queue with someone the host removes. */
export function whatLeaves(songs: number): string {
  if (songs === 0) return "Their votes leave the queue.";
  return songs === 1
    ? "Their song and their votes leave the queue."
    : `Their ${songs} songs and their votes leave the queue.`;
}
