import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import type { ReactNode } from "react";
import { useEffect } from "react";

import { useThemeStore } from "../stores/theme";

const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: 1,
      staleTime: 5_000,
      refetchOnWindowFocus: false,
    },
  },
});

function ThemeWatcher() {
  const syncSystem = useThemeStore((state) => state.syncSystem);

  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const handleChange = () => syncSystem();
    syncSystem();
    media.addEventListener("change", handleChange);
    return () => media.removeEventListener("change", handleChange);
  }, [syncSystem]);

  return null;
}

export function AppProviders({ children }: { children: ReactNode }) {
  return (
    <QueryClientProvider client={queryClient}>
      <ThemeWatcher />
      {children}
    </QueryClientProvider>
  );
}
