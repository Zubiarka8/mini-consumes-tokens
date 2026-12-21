import { createBrowserRouter } from 'react-router';
import { RouteError } from './routes/error.tsx';
import { addToCartAction, ProductPage, productLoader } from './routes/product.tsx';
import { ProductsPage, productsLoader } from './routes/products.tsx';
import { RootLayout } from './routes/root.tsx';

export const router = createBrowserRouter([
  {
    path: '/',
    Component: RootLayout,
    ErrorBoundary: RouteError,
    children: [
      { index: true, Component: ProductsPage, loader: productsLoader },
      { path: 'products/:id', Component: ProductPage, loader: productLoader, action: addToCartAction },
      { path: 'admin', lazy: () => import('./routes/admin.tsx') },
    ],
  },
]);
