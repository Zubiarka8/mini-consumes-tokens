import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
  type ReactNode,
} from "react";
import { api } from "../api/client";
import type { Session } from "../types";

interface SessionState extends Session {
  ready: boolean;
  refresh: () => Promise<void>;
  replace: (session: Session) => void;
}

const SessionContext = createContext<SessionState | null>(null);

export function SessionProvider({ children }: { children: ReactNode }) {
  const [session, setSession] = useState<Session>({
    user: null,
    membership: null,
    cartCount: 0,
  });
  const [ready, setReady] = useState(false);
  const refresh = useCallback(
    () =>
      api<Session>("/session")
        .then(setSession)
        .finally(() => setReady(true)),
    [],
  );
  useEffect(() => {
    refresh().catch(() => undefined);
  }, [refresh]);
  return (
    <SessionContext.Provider
      value={{ ...session, ready, refresh, replace: setSession }}
    >
      {children}
    </SessionContext.Provider>
  );
}

export function useSession(): SessionState {
  const session = useContext(SessionContext);
  if (!session)
    throw new Error("useSession must be used inside SessionProvider");
  return session;
}
