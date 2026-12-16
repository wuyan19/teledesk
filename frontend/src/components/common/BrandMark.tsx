import { useId } from "react";

/** Teledesk 品牌标识：Telegram 蓝底上的隐身飞翼。 */
export function BrandMark({ className }: { className?: string }) {
  const rawId = useId();
  const uid = rawId.replace(/[^a-zA-Z0-9_-]/g, "");
  const backgroundId = `td-icon-bg-${uid}`;
  const bodyId = `td-icon-body-${uid}`;

  return (
    <svg
      viewBox="0 0 128 128"
      className={className}
      aria-hidden="true"
      focusable="false"
    >
      <defs>
        <linearGradient id={backgroundId} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#38C3EB" />
          <stop offset="100%" stopColor="#0875D5" />
        </linearGradient>
        <linearGradient id={bodyId} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#FFFFFF" />
          <stop offset="100%" stopColor="#DDF1FC" />
        </linearGradient>
      </defs>

      <rect width="128" height="128" rx="28" fill={`url(#${backgroundId})`} />

      <path
        d="M64 15 L77 45 L112 77 L117 94 L78 83 L64 109 L50 83 L11 94 L16 77 L51 45 Z"
        fill={`url(#${bodyId})`}
      />
      <path
        d="M64 15 L70 27 L70 83 L64 95 L58 83 L58 27 Z"
        fill="#FFFFFF"
        opacity="0.62"
      />
      <path d="M51 72 L20 89 L52 80 Z" fill="#C6E8F9" opacity="0.75" />
      <path d="M77 72 L108 89 L76 80 Z" fill="#C6E8F9" opacity="0.75" />
      <path d="M58 83 L64 77 L70 83 L64 80 Z" fill="#1688D0" />
    </svg>
  );
}
