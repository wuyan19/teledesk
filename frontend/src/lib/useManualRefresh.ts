import { useRef, useState } from "react";

/**
 * 把“用户主动刷新”的 loading 与后台轮询区分开。
 * 避免自动轮询时刷新按钮周期性地变成禁用和旋转状态。
 */
export function useManualRefresh() {
  const [refreshing, setRefreshing] = useState(false);
  const activeRef = useRef(false);

  const refresh = async (...actions: Array<() => Promise<unknown>>) => {
    if (activeRef.current) {
      return;
    }
    activeRef.current = true;
    setRefreshing(true);
    try {
      await Promise.all(actions.map((action) => action()));
    } finally {
      activeRef.current = false;
      setRefreshing(false);
    }
  };

  return { refreshing, refresh };
}
