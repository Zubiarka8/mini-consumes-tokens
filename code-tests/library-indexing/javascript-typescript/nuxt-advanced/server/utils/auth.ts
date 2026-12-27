import type { H3Event } from 'h3';

export function requireAdmin(event: H3Event): void {
  const { adminToken } = useRuntimeConfig(event);
  if (!adminToken || getHeader(event, 'authorization') !== `Bearer ${adminToken}`) {
    throw createError({ statusCode: 401, statusMessage: 'Unauthorized' });
  }
}
