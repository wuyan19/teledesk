import { createHashRouter } from "react-router-dom";

import { AppShell } from "../components/layout/AppShell";
import { AccountsPage } from "../features/accounts/AccountsPage";
import { ChannelsPage } from "../features/channels/ChannelsPage";
import { ChatsPage } from "../features/chats/ChatsPage";
import { ContactsPage } from "../features/contacts/ContactsPage";
import { DashboardPage } from "../features/dashboard/DashboardPage";
import { MessagesPage } from "../features/messages/MessagesPage";
import { ModulePage } from "../features/placeholder/ModulePage";
import { SettingsPage } from "../features/settings/SettingsPage";
import { modules } from "../lib/navigation";

const implemented = new Set([
  "dashboard",
  "accounts",
  "chats",
  "contacts",
  "channels",
  "messages",
  "settings",
]);

const placeholderRoutes = modules
  .filter((module) => !implemented.has(module.key))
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
      { path: "chats", element: <ChatsPage /> },
      { path: "contacts", element: <ContactsPage /> },
      { path: "channels", element: <ChannelsPage /> },
      { path: "messages", element: <MessagesPage /> },
      { path: "settings", element: <SettingsPage /> },
      ...placeholderRoutes,
    ],
  },
]);
