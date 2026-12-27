import { Outlet, useNavigation } from 'react-router';
import { Header } from '../components/Header.tsx';

export function RootLayout() {
  const navigation = useNavigation();
  return (
    <>
      <Header />
      <main aria-busy={navigation.state === 'loading'}>
        <Outlet />
      </main>
    </>
  );
}
