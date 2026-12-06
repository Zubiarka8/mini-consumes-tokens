import unittest

from store.common.errors import AuthenticationError, ConflictError, PermissionDeniedError, ValidationError
from store.constants import MAX_FAILED_LOGINS
from store.identity.authorization import requires
from store.identity.models import Permission
from tests.support import StoreTestCase


class PasswordTests(StoreTestCase):
    def test_weak_passwords_are_rejected(self) -> None:
        for weak in ("short", "alllowercase1", "NoDigitsHere"):
            with self.assertRaises(ValidationError, msg=weak):
                self.app.authentication.register_user("newuser", weak)

    def test_hash_is_salted(self) -> None:
        auth = self.app.authentication
        first = auth.register_user("first", "Strong123")
        second = auth.register_user("second", "Strong123")
        self.assertNotEqual(first.password_hash, second.password_hash)
        self.assertNotIn("Strong123", first.password_hash)

    def test_duplicate_username(self) -> None:
        with self.assertRaises(ConflictError):
            self.app.authentication.register_user("ana", "Another123")


class LoginTests(StoreTestCase):
    def test_login_and_logout(self) -> None:
        session = self.app.authentication.login("ana", "Secret123")
        self.assertTrue(self.app.authentication.logout(session.token))
        self.assertFalse(self.app.authentication.logout(session.token))

    def test_wrong_password(self) -> None:
        with self.assertRaises(AuthenticationError):
            self.app.authentication.login("ana", "WrongPass1")

    def test_unknown_user(self) -> None:
        with self.assertRaises(AuthenticationError):
            self.app.authentication.login("ghost", "Whatever123")

    def test_lockout_after_repeated_failures(self) -> None:
        for _ in range(MAX_FAILED_LOGINS):
            with self.assertRaises(AuthenticationError):
                self.app.authentication.login("ana", "WrongPass1")
        with self.assertRaises(AuthenticationError) as caught:
            self.app.authentication.login("ana", "Secret123")
        self.assertIn("locked", str(caught.exception))

    def test_lockout_ends_with_time(self) -> None:
        for _ in range(MAX_FAILED_LOGINS):
            with self.assertRaises(AuthenticationError):
                self.app.authentication.login("ana", "WrongPass1")
        self.clock.advance(hours=1)
        self.assertTrue(self.app.authentication.login("ana", "Secret123").token)

    def test_change_password(self) -> None:
        self.app.authentication.change_password("ana", "Secret123", "Brandnew456")
        self.assertTrue(self.app.authentication.login("ana", "Brandnew456").token)
        with self.assertRaises(AuthenticationError):
            self.app.authentication.login("ana", "Secret123")


class SessionTests(StoreTestCase):
    def test_validate_returns_user(self) -> None:
        session = self.app.authentication.login("ana", "Secret123")
        user = self.app.authentication._sessions.validate(session.token)
        self.assertEqual(user.username, "ana")

    def test_session_expires(self) -> None:
        session = self.app.authentication.login("ana", "Secret123")
        self.clock.advance(days=3)
        with self.assertRaises(AuthenticationError):
            self.app.authentication._sessions.validate(session.token)

    def test_scoped_session_closes_on_exit(self) -> None:
        manager = self.app.authentication._sessions
        user = manager.validate(self.app.authentication.login("ana", "Secret123").token)
        with manager.scoped_session(user) as session:
            self.assertTrue(manager.validate(session.token))
        with self.assertRaises(AuthenticationError):
            manager.validate(session.token)


class AuthorizationTests(StoreTestCase):
    class Service:
        def __init__(self, authorization) -> None:
            self.authorization = authorization

        @requires(Permission.MANAGE_CATALOG)
        def edit(self, value: int) -> int:
            return value * 2

    def user(self, name: str):
        return self.app.authentication._users.find_by_username(name)

    def test_admin_may_manage_catalog(self) -> None:
        service = self.Service(self.app.authorization)
        self.assertEqual(service.edit(4, actor=self.user("admin")), 8)

    def test_customer_may_not(self) -> None:
        service = self.Service(self.app.authorization)
        with self.assertRaises(PermissionDeniedError):
            service.edit(4, actor=self.user("ana"))

    def test_actor_is_required(self) -> None:
        with self.assertRaises(TypeError):
            self.Service(self.app.authorization).edit(4)  # type: ignore[call-arg]

    def test_wrapper_keeps_the_name(self) -> None:
        self.assertEqual(self.Service.edit.__name__, "edit")


if __name__ == "__main__":
    unittest.main()
