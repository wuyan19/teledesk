import { createHashRouter } from "react-router-dom";

import { AppShell } from "../components/layout/AppShell";
import { AccountsPage } from "../features/accounts/AccountsPage";
import { AutomationPage } from "../features/automation/AutomationPage";
import { ChannelsPage } from "../features/channels/ChannelsPage";
import { ChatsPage } from "../features/chats/ChatsPage";
import { ContactsPage } from "../features/contacts/ContactsPage";
import { DashboardPage } from "../features/dashboard/DashboardPage";
import { ForwardingPage } from "../features/forwarding/ForwardingPage";
import { LogsPage } from "../features/logs/LogsPage";
import { MessagesPage } from "../features/messages/MessagesPage";
import { MonitoringPage } from "../features/monitoring/MonitoringPage";
import { SchedulerPage } from "../features/scheduler/SchedulerPage";
import { SettingsPage } from "../features/settings/SettingsPage";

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
      { path: "forwarding", element: <ForwardingPage /> },
      { path: "automation", element: <AutomationPage /> },
      { path: "scheduler", element: <SchedulerPage /> },
      { path: "monitoring", element: <MonitoringPage /> },
      { path: "logs", element: <LogsPage /> },
      { path: "settings", element: <SettingsPage /> },
    ],
  },
]);
