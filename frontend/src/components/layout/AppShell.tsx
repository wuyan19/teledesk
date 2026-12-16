import { useEffect, useRef, useState } from "react";
import { Outlet, useLocation } from "react-router-dom";

import { subscribeToEvents } from "../../lib/events";
import { Toaster } from "../common/Toaster";
import { MobileSidebar, Sidebar } from "./Sidebar";
import { TopBar } from "./TopBar";

export function AppShell() {
  const { pathname } = useLocation();
  const [navOpen, setNavOpen] = useState(false);
  const mainRef = useRef<HTMLElement>(null);

  // 事件通道在应用壳层常驻，顶部状态与事件流不再依赖当前停留在哪一页。
  useEffect(() => {
    let active = true;
    let dispose: (() => void) | undefined;
    void subscribeToEvents()
      .then((unsubscribe) => {
        if (active) {
          dispose = unsubscribe;
        } else {
          unsubscribe();
        }
      })
      .catch(() => {
        // 事件通道连接失败时保持“未连接”状态，由页面查询结果兜底。
      });
    return () => {
      active = false;
      dispose?.();
    };
  }, []);

  useEffect(() => {
    setNavOpen(false);
    mainRef.current?.scrollTo({ top: 0 });
  }, [pathname]);

  return (
    <div className="flex h-full w-full overflow-hidden bg-background">
      <a href="#main-content" className="skip-link">
        跳到主要内容
      </a>
      <Sidebar />
      <MobileSidebar open={navOpen} onClose={() => setNavOpen(false)} />
      <div className="flex min-w-0 flex-1 flex-col">
        <TopBar onMenu={() => setNavOpen(true)} />
        <main
          id="main-content"
          ref={mainRef}
          tabIndex={-1}
          className="flex-1 overflow-y-auto px-4 py-5 outline-none sm:px-6 sm:py-6 lg:px-8 lg:py-7"
        >
          <div key={pathname} className="route-enter">
            <Outlet />
          </div>
        </main>
      </div>
      <Toaster />
    </div>
  );
}
