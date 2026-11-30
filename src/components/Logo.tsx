export function Logo({ size = 18 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true">
      <rect x="1" y="1" width="30" height="30" rx="6" fill="#2563EB" />
      <path d="M9 8h7.5c5 0 8.5 3.2 8.5 8s-3.5 8-8.5 8H9V8zm4 3.6v8.8h3.3c2.8 0 4.6-1.7 4.6-4.4s-1.8-4.4-4.6-4.4H13z" fill="#F8FAFC" />
    </svg>
  );
}
