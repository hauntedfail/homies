import { useId } from "react";

interface HomiesMarkProps {
  size?: number;
}

export function HomiesMark({ size = 30 }: HomiesMarkProps) {
  const rawId = useId();
  const uid = rawId.replace(/[^a-zA-Z0-9_-]/g, "");
  const faceGradId = `hm-face-${uid}`;
  const glossGradId = `hm-gloss-${uid}`;
  const cheekGradId = `hm-cheek-${uid}`;
  const shadowGradId = `hm-shadow-${uid}`;
  const knuckleGradId = `hm-knuckle-${uid}`;
  const thumbGradId = `hm-thumb-${uid}`;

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
        <radialGradient id={faceGradId} cx="38%" cy="28%" r="72%" fx="34%" fy="24%">
          <stop offset="0%" stopColor="#FFF2AE" />
          <stop offset="48%" stopColor="#FFCA3A" />
          <stop offset="86%" stopColor="#F29818" />
          <stop offset="100%" stopColor="#D9740A" />
        </radialGradient>
        <linearGradient id={glossGradId} x1="24" y1="5" x2="24" y2="19" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#FFFFFF" stopOpacity="0.44" />
          <stop offset="100%" stopColor="#FFFFFF" stopOpacity="0" />
        </linearGradient>
        <radialGradient id={cheekGradId} cx="50%" cy="50%" r="50%">
          <stop offset="0%" stopColor="#FF6D4D" stopOpacity="0.32" />
          <stop offset="100%" stopColor="#FF6D4D" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={shadowGradId} cx="50%" cy="50%" r="50%">
          <stop offset="0%" stopColor="#8C4200" stopOpacity="0.34" />
          <stop offset="100%" stopColor="#8C4200" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={knuckleGradId} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#FFE684" />
          <stop offset="55%" stopColor="#FFBF2E" />
          <stop offset="100%" stopColor="#DE7D0B" />
        </linearGradient>
        <linearGradient id={thumbGradId} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#FFE073" />
          <stop offset="100%" stopColor="#D9770A" />
        </linearGradient>
      </defs>

      <circle cx="23.5" cy="23.5" r="19.5" fill={`url(#${faceGradId})`} />
      <ellipse cx="23.5" cy="12.8" rx="12" ry="5.8" fill={`url(#${glossGradId})`} />

      <circle cx="13.2" cy="25.8" r="4.5" fill={`url(#${cheekGradId})`} />
      <circle cx="33.0" cy="24.8" r="4.1" fill={`url(#${cheekGradId})`} />

      <path
        d="M13.5 21.2 C14.9 18.4, 18.4 18.4, 19.8 21.2"
        stroke="#3B200B"
        strokeWidth="2.55"
        strokeLinecap="round"
      />

      <path
        d="M26.6 16.4 C28.8 15.1, 31.8 15.3, 33.6 16.8"
        stroke="#573010"
        strokeWidth="2.0"
        strokeLinecap="round"
      />
      <ellipse cx="30.0" cy="20.9" rx="2.3" ry="2.65" fill="#3B200B" />
      <circle cx="29.2" cy="19.9" r="0.85" fill="#FFFFFF" />

      <path
        d="M15.4 27.6 C19.2 32.5, 27.6 32.1, 32.0 26.6"
        stroke="#3B200B"
        strokeWidth="2.55"
        strokeLinecap="round"
      />

      <circle cx="36.0" cy="36.2" r="9.4" fill={`url(#${shadowGradId})`} />

      <g transform="translate(27.8, 28.2)">
        <rect
          x="1.8"
          y="5.8"
          width="13.4"
          height="9.2"
          rx="4.4"
          fill={`url(#${knuckleGradId})`}
          stroke="#B56008"
          strokeWidth="0.6"
        />
        <rect
          x="1.4"
          y="1.4"
          width="3.4"
          height="7.6"
          rx="1.7"
          fill={`url(#${knuckleGradId})`}
          stroke="#B56008"
          strokeWidth="0.6"
        />
        <rect
          x="4.8"
          y="0.6"
          width="3.5"
          height="8.4"
          rx="1.75"
          fill={`url(#${knuckleGradId})`}
          stroke="#B56008"
          strokeWidth="0.6"
        />
        <rect
          x="8.3"
          y="0.8"
          width="3.5"
          height="8.2"
          rx="1.75"
          fill={`url(#${knuckleGradId})`}
          stroke="#B56008"
          strokeWidth="0.6"
        />
        <rect
          x="11.8"
          y="2.0"
          width="3.2"
          height="7.0"
          rx="1.6"
          fill={`url(#${knuckleGradId})`}
          stroke="#B56008"
          strokeWidth="0.6"
        />
        <rect
          x="1.2"
          y="8.2"
          width="9.2"
          height="4.4"
          rx="2.2"
          transform="rotate(-7 5.8 10.4)"
          fill={`url(#${thumbGradId})`}
          stroke="#B56008"
          strokeWidth="0.65"
        />
      </g>
    </svg>
  );
}
