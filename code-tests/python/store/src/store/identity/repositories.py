"""Identity storage."""

from __future__ import annotations

from store.identity.models import Session, User
from store.persistence.repository import InMemoryRepository


class UserRepository(InMemoryRepository[User]):
    entity_name = "user"

    def find_by_username(self, username: str) -> User | None:
        return self.first_where(lambda user: user.username == username)


class SessionRepository(InMemoryRepository[Session]):
    entity_name = "session"

    def find_by_token(self, token: str) -> Session | None:
        return self.first_where(lambda session: session.token == token)

    def for_user(self, user_id: str) -> list[Session]:
        return self.find_where(lambda session: session.user_id == user_id)
