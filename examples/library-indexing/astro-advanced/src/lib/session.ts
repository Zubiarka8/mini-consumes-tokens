import type { AstroCookies } from 'astro';

export function readUser(cookies: AstroCookies): { name: string } | null {
  const name = cookies.get('user')?.value;
  return name ? { name } : null;
}
