import { Banner } from "@/components/Banner";

/** Why the last action was refused, in the node's words. Nothing when it went through. */
export function Problem({ text }: { text: string | null }) {
  if (text === null) return null;
  return <Banner icon="alert-circle" kind="problem" title={text} />;
}
