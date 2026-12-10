import { Badge } from "../../components/common/Badge";
import { Card } from "../../components/common/Card";
import { PageHeader } from "../../components/common/PageHeader";
import type { AppModule } from "../../lib/navigation";

interface ModulePageProps {
  module: AppModule;
}

/** 尚未接入数据的模块：展示范围与阶段，避免空白页面。 */
export function ModulePage({ module: appModule }: ModulePageProps) {
  return (
    <div className="mx-auto max-w-3xl">
      <PageHeader
        eyebrow={appModule.groupLabel}
        title={appModule.label}
        description={appModule.summary}
        actions={<Badge tone="signal">{appModule.phase}</Badge>}
      />

      <Card className="mt-6 p-6">
        <h2 className="font-mono text-[9px] uppercase tracking-[0.2em] text-muted">
          模块范围
        </h2>
        <ul className="mt-4 space-y-3">
          {appModule.capabilities.map((capability) => (
            <li key={capability} className="flex items-start gap-3">
              <span className="mt-2 h-1 w-1 shrink-0 rounded-full bg-petrol/60" />
              <span className="text-[13px] leading-relaxed text-ink/85">
                {capability}
              </span>
            </li>
          ))}
        </ul>

        <p className="mt-6 border-t border-line pt-4 text-[11px] leading-relaxed text-muted">
          领域模型、仓储接口与应用服务已就绪；界面将在 {appModule.phase}
          接入真实数据。
        </p>
      </Card>
    </div>
  );
}
