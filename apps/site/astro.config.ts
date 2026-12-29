import { defineConfig, fontProviders } from "astro/config";

// Where the site is served. The defaults are the GitHub project site; set
// SITE_URL and SITE_BASE to move it (a custom domain is SITE_BASE=/).
// Nothing else in the site knows the address: links go through `lib/paths.ts`.
const site = process.env.SITE_URL || "https://xiduzo.github.io";
const base = process.env.SITE_BASE || "/t3-fissa";

export default defineConfig({
  site,
  base,
  output: "static",
  // `j.html`, not `j/index.html`: GitHub Pages then serves `/j` itself,
  // without a redirect to `/j/` on the way to an invite.
  build: { format: "file" },
  devToolbar: { enabled: false },
  // Whitespace as HTML reads it. Astro's default since version 7 is JSX's,
  // which drops the space where a sentence breaks before a link.
  compressHTML: true,
  // No page is Markdown. Its highlighter would write inline styles, which the
  // policy below refuses.
  markdown: { syntaxHighlight: false },
  // Inter, the app's typeface, served from the site itself.
  fonts: [
    {
      provider: fontProviders.local(),
      name: "Inter",
      cssVariable: "--font-inter",
      fallbacks: ["system-ui", "sans-serif"],
      options: {
        variants: [
          {
            src: ["@fontsource-variable/inter/files/inter-latin-wght-normal.woff2"],
            weight: "100 900",
            style: "normal",
          },
        ],
      },
    },
  ],
  security: {
    // A policy in each page: its own scripts and styles and nothing else,
    // and no way to send anything out. The join page reads an invite.
    csp: {
      directives: [
        "default-src 'none'",
        "img-src 'self' data:",
        "font-src 'self'",
        "connect-src 'none'",
        "form-action 'none'",
        "base-uri 'none'",
      ],
    },
  },
});
