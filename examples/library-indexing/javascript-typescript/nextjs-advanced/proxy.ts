import { NextResponse, type NextRequest } from 'next/server';
import { ADMIN_COOKIE } from './lib/session.ts';

// An optimistic check only; the action and pages re-check the session.
export function proxy(request: NextRequest) {
  if (!request.cookies.has(ADMIN_COOKIE)) {
    return NextResponse.redirect(new URL('/', request.url));
  }
  return NextResponse.next();
}

export const config = {
  matcher: '/admin/:path*',
};
