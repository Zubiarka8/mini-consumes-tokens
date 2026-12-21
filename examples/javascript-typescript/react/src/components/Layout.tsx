import { Link, NavLink, Outlet, useLocation, useNavigate } from "react-router";
import { api } from "../api/client";
import { useSession } from "../hooks/useSession";
import { useEffect, useState } from "react";
export function Layout() {
  const { user, membership, cartCount, refresh } = useSession();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  // Bootstrap's collapse markup driven by React state, so the Bootstrap JS bundle is not needed.
  const [menuOpen, setMenuOpen] = useState(false);
  useEffect(() => setMenuOpen(false), [pathname]);
  const logout = async () => {
    await api("/logout", "POST", {});
    await refresh();
    navigate("/");
  };
  const item = (to: string, label: string, end = false) => (
    <li className="nav-item">
      <NavLink
        to={to}
        end={end}
        className="nav-link"
      >
        {label}
      </NavLink>
    </li>
  );
  return (
    <>
      <header
        className="navbar navbar-expand-lg bg-dark border-bottom"
        data-bs-theme="dark"
      >
        <nav
          className="container"
          aria-label="Main"
        >
          <Link
            to="/"
            className="navbar-brand fw-bold"
          >
            Pearleye Supply
          </Link>
          <button
            type="button"
            className="navbar-toggler"
            aria-controls="main-nav"
            aria-expanded={menuOpen}
            aria-label="Toggle navigation"
            onClick={() => setMenuOpen((open) => !open)}
          >
            <span className="navbar-toggler-icon" />
          </button>
          <div
            id="main-nav"
            className={`collapse navbar-collapse${menuOpen ? " show" : ""}`}
          >
            <ul className="navbar-nav me-auto">
              {item("/", "Catalog", true)}
              {item(
                "/membership",
                membership ? `${membership.name} member` : "Membership",
              )}
              {user && item("/favorites", "Favorites")}
              {user && item("/orders", "Orders")}
              {user && user.role !== "customer" && item("/admin", "Admin")}
            </ul>
            <ul className="navbar-nav align-items-lg-center">
              {item("/cart", `Cart (${cartCount})`)}
              {user ? (
                <>
                  {item("/account", user.name)}
                  <li className="nav-item">
                    <button
                      type="button"
                      className="btn btn-outline-light ms-lg-2 my-2 my-lg-0"
                      onClick={logout}
                    >
                      Log out
                    </button>
                  </li>
                </>
              ) : (
                item("/login", "Log in")
              )}
            </ul>
          </div>
        </nav>
      </header>
      <main className="container py-4">
        <Outlet />
      </main>
      <footer className="container py-4 small text-body-secondary border-top">
        Fictional demo shop: no real payments or shipments.{" "}
        <a href="/photos/CREDITS.md">Photo credits</a>
      </footer>
    </>
  );
}
