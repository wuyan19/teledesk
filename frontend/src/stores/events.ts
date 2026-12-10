import { create } from "zustand";

import type { EventEnvelope } from "../types/api";

interface EventState {
  events: EventEnvelope[];
  connected: boolean;
  push: (event: EventEnvelope) => void;
  setConnected: (connected: boolean) => void;
}

const MAX_EVENTS = 50;

/** 前端侧的事件缓存，只保留最近的事件用于监控面板。 */
export const useEventStore = create<EventState>((set) => ({
  events: [],
  connected: false,
  push: (event) =>
    set((state) => ({
      events: [event, ...state.events].slice(0, MAX_EVENTS),
    })),
  setConnected: (connected) => set({ connected }),
}));
