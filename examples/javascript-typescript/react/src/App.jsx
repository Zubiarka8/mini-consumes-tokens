import { BrowserRouter, Route, Routes } from "react-router";
import { Layout } from "./components/Layout";
import { RequireUser } from "./components/RequireUser";
import { NotFound } from "./components/Status";
import { SessionProvider } from "./hooks/useSession";
import { Account } from "./pages/Account";
import { Admin } from "./pages/Admin";
import { Cart } from "./pages/Cart";
import { Catalog } from "./pages/Catalog";
import { Checkout } from "./pages/Checkout";
import { Favorites } from "./pages/Favorites";
import { Login } from "./pages/Login";
import { Membership } from "./pages/Membership";
import { OrderDetail } from "./pages/OrderDetail";
import { Orders } from "./pages/Orders";
import { ProductDetail } from "./pages/ProductDetail";
import "./App.css";

export default function App() {
  return (
    <SessionProvider>
      <BrowserRouter>
        <Routes>
          <Route element={<Layout />}>
            <Route
              index
              element={<Catalog />}
            />
            <Route
              path="products/:slug"
              element={<ProductDetail />}
            />
            <Route
              path="cart"
              element={<Cart />}
            />
            <Route
              path="membership"
              element={<Membership />}
            />
            <Route
              path="login"
              element={<Login />}
            />
            <Route element={<RequireUser />}>
              <Route
                path="account"
                element={<Account />}
              />
              <Route
                path="favorites"
                element={<Favorites />}
              />
              <Route
                path="checkout"
                element={<Checkout />}
              />
              <Route
                path="orders"
                element={<Orders />}
              />
              <Route
                path="orders/:number"
                element={<OrderDetail />}
              />
            </Route>
            <Route element={<RequireUser roles={["support", "manager"]} />}>
              <Route
                path="admin"
                element={<Admin />}
              />
            </Route>
            <Route
              path="*"
              element={<NotFound />}
            />
          </Route>
        </Routes>
      </BrowserRouter>
    </SessionProvider>
  );
}
