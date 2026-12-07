interface HomiesMarkProps {
  size?: number;
}

export function HomiesMark({ size = 32 }: HomiesMarkProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 48 48"
      fill="none"
      role="img"
      aria-label="Homies mark"
    >
      <defs>
        <linearGradient id="homies-mark-outer" x1="6" y1="6" x2="42" y2="42" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#53A6F5" />
          <stop offset="55%" stopColor="#3390EC" />
          <stop offset="100%" stopColor="#1C6EC2" />
        </linearGradient>
        <linearGradient id="homies-mark-inner" x1="12" y1="36" x2="36" y2="12" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#1C6EC2" />
          <stop offset="100%" stopColor="#6DB3F2" />
        </linearGradient>
      </defs>
      <rect
        x="4"
        y="4"
        width="40"
        height="40"
        rx="11"
        fill="rgba(51, 144, 236, 0.14)"
        stroke="url(#homies-mark-outer)"
        strokeWidth="2.2"
      />
      <path
        d="M14 14V34M34 14V34M14 24H34"
        stroke="url(#homies-mark-outer)"
        strokeWidth="3.2"
        strokeLinecap="square"
      />
      <path
        d="M20 14H28L24 24L28 34H20"
        stroke="url(#homies-mark-inner)"
        strokeWidth="2.2"
        strokeLinejoin="miter"
      />
    </svg>
  );
}
