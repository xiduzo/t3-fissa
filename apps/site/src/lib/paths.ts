// The site can live under a sub-path (`base` in astro.config.ts). Every link
// to a page or a file of the site goes through here.

const base = import.meta.env.BASE_URL.replace(/\/+$/, "");

/** Where a page of this site is, such as `/` or `/privacy`. */
export function href(path: `/${string}`): string {
  return `${base}${path}`;
}

/** The same, with the site's address in front: for canonical links and cards. */
export function absolute(path: string, site: URL | undefined): string {
  return new URL(path, site).href;
}
