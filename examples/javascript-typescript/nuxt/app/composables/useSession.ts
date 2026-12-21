export interface SessionUser {
  id: number;
  email: string;
  name: string;
  role: "customer" | "support" | "manager";
  plan_code: string | null;
}

// $fetch errors carry the server's message in data; fall back to the status text.
export function errorMessage(error: unknown): string {
  const failure = error as {
    data?: { message?: string };
    statusMessage?: string;
    message?: string;
  } | null;
  return (
    failure?.data?.message ??
    failure?.statusMessage ??
    failure?.message ??
    "Something went wrong"
  );
}

export function errorField(error: unknown): string {
  return (
    (error as { data?: { data?: { field?: string } } } | null)?.data?.data
      ?.field ?? ""
  );
}

export function errorFields(error: unknown): Record<string, string> {
  return (
    (error as { data?: { data?: { fields?: Record<string, string> } } } | null)
      ?.data?.data?.fields ?? {}
  );
}

export function useSession() {
  const user = useState<SessionUser | null>("session-user", () => null);
  const loaded = useState("session-loaded", () => false);
  const requestFetch = useRequestFetch();

  async function refresh(): Promise<SessionUser | null> {
    user.value = await requestFetch<SessionUser | null>("/api/auth/me");
    loaded.value = true;
    return user.value;
  }

  async function logout(): Promise<void> {
    await $fetch("/api/auth/logout", { method: "POST" });
    user.value = null;
    await navigateTo("/");
  }

  const isStaff = computed(
    () => user.value?.role === "support" || user.value?.role === "manager",
  );
  const isManager = computed(() => user.value?.role === "manager");
  return { user, loaded, refresh, logout, isStaff, isManager };
}
