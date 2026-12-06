/** @param {import('@sveltejs/kit').Cookies} cookies */
export function readUser(cookies) {
  const name = cookies.get('user');
  return name ? { name } : null;
}
