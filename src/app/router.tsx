import { createHashRouter } from "react-router-dom";

import { AppShell } from "../components/layout/AppShell";
import { AccountsPage } from "../features/accounts/AccountsPage";
import { DashboardPage } from "../features/dashboard/DashboardPage";
import { ModulePage } from "../features/placeholder/ModulePage";
import { SettingsPage } from "../features/settings/SettingsPage";
import { modules } from "../lib/navigation";

const placeholderRoutes = modules
  .filter((module) => !["dashboard", "accounts", "settings"].includes(module.key))
  .map((module) => ({
    path: module.path.replace(/^\//, ""),
    element: <ModulePage module={module} />,
  }));

export const router = createHashRouter([
  {
    path: "/",
    element: <AppShell />,
    children: [
      { index: true, element: <DashboardPage /> },
      { path: "accounts", element: <AccountsPage /> },
      { path: "settings", element: <SettingsPage /> },
      ...placeholderRoutes,
    ],
  },
]);
