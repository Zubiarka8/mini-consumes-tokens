"""User registration and login."""

from __future__ import annotations

from datetime import datetime, timedelta

from store.common.clock import Clock
from store.common.errors import AuthenticationError, ConflictError
from store.common.identifiers import IdGenerator
from store.common.validation import require_non_empty
from store.constants import LOCKOUT_MINUTES, MAX_FAILED_LOGINS
from store.identity.models import Session, User
from store.identity.password import PasswordHasher, check_password_strength
from store.identity.repositories import UserRepository
from store.identity.session_manager import SessionManager


class AuthenticationService:
    def __init__(self, users: UserRepository, sessions: SessionManager, hasher: PasswordHasher,
                 ids: IdGenerator, clock: Clock) -> None:
        self._users = users
        self._sessions = sessions
        self._hasher = hasher
        self._ids = ids
        self._clock = clock

    def register_user(self, username: str, password: str, *, roles: set[str] | None = None,
                      customer_id: str | None = None) -> User:
        username = require_non_empty(username, "username")
        if self._users.find_by_username(username) is not None:
            raise ConflictError(f"username already taken: {username}")
        check_password_strength(password)
        salt = self._hasher.generate_salt()
        user = User(id=self._ids.next_id("usr"), username=username,
                    password_hash=self._hasher.hash(password, salt), salt=salt,
                    role_names=roles or {"customer"}, customer_id=customer_id,
                    created_at=self._clock.now())
        return self._users.add(user)

    def login(self, username: str, password: str) -> Session:
        user = self._users.find_by_username(username)
        if user is None or not user.active:
            raise AuthenticationError("unknown user or inactive account")
        now = self._clock.now()
        if user.is_locked(now):
            raise AuthenticationError("account temporarily locked")
        if not self._hasher.verify(password, user.salt, user.password_hash):
            self._record_failure(user, now)
            raise AuthenticationError("wrong password")
        user.failed_attempts = 0
        user.locked_until = None
        self._users.update(user)
        return self._sessions.open_session(user)

    def logout(self, token: str) -> bool:
        return self._sessions.close_session(token)

    def change_password(self, username: str, old_password: str, new_password: str) -> None:
        user = self._users.find_by_username(username)
        if user is None or not self._hasher.verify(old_password, user.salt, user.password_hash):
            raise AuthenticationError("wrong password")
        check_password_strength(new_password)
        user.salt = self._hasher.generate_salt()
        user.password_hash = self._hasher.hash(new_password, user.salt)
        self._users.update(user)
        self._sessions.revoke_all(user.id)

    def _record_failure(self, user: User, now: datetime) -> None:
        user.failed_attempts += 1
        if user.failed_attempts >= MAX_FAILED_LOGINS:
            user.locked_until = now + timedelta(minutes=LOCKOUT_MINUTES)
            user.failed_attempts = 0
        self._users.update(user)
