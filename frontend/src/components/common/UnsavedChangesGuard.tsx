import { useBlocker } from "react-router-dom";

import { ConfirmDialog } from "./ConfirmDialog";

interface UnsavedChangesGuardProps {
  dirty: boolean;
  description?: string;
}

/** 阻止在存在未保存修改时离开当前页面。 */
export function UnsavedChangesGuard({
  dirty,
  description = "当前页面有尚未保存的修改，离开后将丢失。",
}: UnsavedChangesGuardProps) {
  const blocker = useBlocker(
    ({ currentLocation, nextLocation }) =>
      dirty && currentLocation.pathname !== nextLocation.pathname,
  );

  return (
    <ConfirmDialog
      open={blocker.state === "blocked"}
      title="放弃未保存的修改？"
      description={description}
      confirmLabel="放弃并离开"
      cancelLabel="继续编辑"
      onCancel={() => blocker.reset?.()}
      onConfirm={() => blocker.proceed?.()}
    />
  );
}
