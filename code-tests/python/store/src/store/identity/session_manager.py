"""Session issuing and validation."""

from __future__ import annotations

import secrets
from collections.abc import Iterator
from contextlib import contextmanager
from datetime import timedelta

from store.common.clock import Clock
from store.common.errors import AuthenticationError
from store.common.identifiers import IdGenerator
from store.constants import SESSION_TTL_MINUTES
from store.identity.models import Session, User
from store.identity.repositories import SessionRepository, UserRepository


class SessionManager:
    def __init__(self, sessions: SessionRepository, users: UserRepository, ids: IdGenerator,
                 clock: Clock, ttl_minutes: int = SESSION_TTL_MINUTES) -> None:
        self._sessions = sessions
        self._users = users
        self._ids = ids
        self._clock = clock
        self._ttl = timedelta(minutes=ttl_minutes)

    def open_session(self, user: User) -> Session:
        now = self._clock.now()
        session = Session(id=self._ids.next_id("ses"), token=secrets.token_urlsafe(24),
                          user_id=user.id, expires_at=now + self._ttl, created_at=now)
        return self._sessions.add(session)

    def validate(self, token: str) -> User:
        session = self._sessions.find_by_token(token)
        if session is None or not session.is_valid(self._clock.now()):
            raise AuthenticationError("invalid or expired session")
        return self._users.get(session.user_id)

    def close_session(self, token: str) -> bool:
        session = self._sessions.find_by_token(token)
        if session is None or session.revoked:
            return False
        session.revoked = True
        self._sessions.update(session)
        return True

    def revoke_all(self, user_id: str) -> int:
        revoked = 0
        for session in self._sessions.for_user(user_id):
            if not session.revoked:
                session.revoked = True
                self._sessions.update(session)
                revoked += 1
        return revoked

    @contextmanager
    def scoped_session(self, user: User) -> Iterator[Session]:
        """Open a session that is always closed when the block ends."""
        session = self.open_session(user)
        try:
            yield session
        finally:
            self.close_session(session.token)
