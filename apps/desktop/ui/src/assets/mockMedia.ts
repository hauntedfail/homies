// Self-contained local preview media assets (zero remote network URLs).

function svgToDataUri(svg: string): string {
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg.trim())}`;
}

export const MOCK_PHOTO_ARCHITECTURAL = svgToDataUri(`
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 600" width="960" height="600">
  <defs>
    <linearGradient id="sky" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#071921"/>
      <stop offset="52%" stop-color="#0d313d"/>
      <stop offset="100%" stop-color="#07151c"/>
    </linearGradient>
    <radialGradient id="glow" cx="72%" cy="28%" r="48%">
      <stop offset="0%" stop-color="#53a6f5" stop-opacity="0.48"/>
      <stop offset="55%" stop-color="#1c6ec2" stop-opacity="0.16"/>
      <stop offset="100%" stop-color="#071921" stop-opacity="0"/>
    </radialGradient>
    <linearGradient id="glass" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#e6fffa" stop-opacity="0.22"/>
      <stop offset="100%" stop-color="#3390ec" stop-opacity="0.06"/>
    </linearGradient>
  </defs>
  <rect width="960" height="600" fill="url(#sky)"/>
  <rect width="960" height="600" fill="url(#glow)"/>
  <g opacity="0.24" stroke="#a9d1f9" stroke-width="1">
    <path d="M0 440 L960 320"/>
    <path d="M0 490 L960 385"/>
    <path d="M0 540 L960 450"/>
  </g>
  <rect x="86" y="74" width="788" height="452" rx="28" fill="url(#glass)" stroke="#99f6e4" stroke-opacity="0.28" stroke-width="1.5"/>
  <rect x="122" y="114" width="218" height="372" rx="18" fill="#081b23" fill-opacity="0.62" stroke="#ffffff" stroke-opacity="0.14"/>
  <rect x="142" y="142" width="178" height="28" rx="14" fill="#ffffff" fill-opacity="0.08"/>
  <rect x="142" y="188" width="178" height="52" rx="12" fill="#3390ec" fill-opacity="0.2" stroke="#53a6f5" stroke-opacity="0.35"/>
  <rect x="142" y="252" width="178" height="44" rx="12" fill="#ffffff" fill-opacity="0.05"/>
  <rect x="142" y="308" width="178" height="44" rx="12" fill="#ffffff" fill-opacity="0.05"/>
  <rect x="142" y="364" width="178" height="44" rx="12" fill="#ffffff" fill-opacity="0.05"/>
  <rect x="364" y="114" width="474" height="56" rx="18" fill="#081b23" fill-opacity="0.55" stroke="#ffffff" stroke-opacity="0.14"/>
  <rect x="384" y="202" width="286" height="84" rx="18" fill="#0f2c36" fill-opacity="0.78" stroke="#ffffff" stroke-opacity="0.12"/>
  <rect x="520" y="308" width="302" height="72" rx="18" fill="#1c6ec2" fill-opacity="0.34" stroke="#a9d1f9" stroke-opacity="0.32"/>
  <rect x="364" y="424" width="474" height="62" rx="31" fill="#081b23" fill-opacity="0.68" stroke="#ffffff" stroke-opacity="0.18"/>
  <circle cx="804" cy="455" r="18" fill="#3390ec"/>
  <text x="142" y="458" fill="#99f6e4" font-family="ui-monospace, SFMono-Regular, monospace" font-size="14" opacity="0.85">HOMIES · LIQUID GLASS</text>
  <text x="392" y="148" fill="#ecfeff" font-family="-apple-system, BlinkMacSystemFont, sans-serif" font-size="18" font-weight="600">macOS 26 NSGlassEffectView + Win11 Mica</text>
</svg>
`);

export const MOCK_PHOTO_SECRET_BLUEPRINT = svgToDataUri(`
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 880 540" width="880" height="540">
  <defs>
    <linearGradient id="secBg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#061318"/>
      <stop offset="100%" stop-color="#0b242c"/>
    </linearGradient>
    <radialGradient id="secGlow" cx="50%" cy="46%" r="52%">
      <stop offset="0%" stop-color="#3390ec" stop-opacity="0.36"/>
      <stop offset="100%" stop-color="#061318" stop-opacity="0"/>
    </radialGradient>
  </defs>
  <rect width="880" height="540" fill="url(#secBg)"/>
  <rect width="880" height="540" fill="url(#secGlow)"/>
  <g stroke="#53a6f5" stroke-opacity="0.18" fill="none">
    <rect x="64" y="54" width="752" height="432" rx="22"/>
    <circle cx="440" cy="242" r="118" stroke-width="1.5"/>
    <circle cx="440" cy="242" r="82" stroke-dasharray="6 6"/>
    <path d="M322 242 H558 M440 124 V360"/>
  </g>
  <rect x="394" y="216" width="92" height="68" rx="14" fill="#16283d" stroke="#a9d1f9" stroke-width="2"/>
  <path d="M416 216 V196 a24 24 0 0 1 48 0 V216" fill="none" stroke="#a9d1f9" stroke-width="2.5"/>
  <text x="440" y="408" text-anchor="middle" fill="#ccfbf1" font-family="ui-monospace, SFMono-Regular, monospace" font-size="18" letter-spacing="3">CHACHA20-POLY1305 VAULT</text>
  <text x="440" y="438" text-anchor="middle" fill="#a9d1f9" fill-opacity="0.72" font-family="ui-monospace, SFMono-Regular, monospace" font-size="13">DECRYPTED IN MEMORY · ZERO PLAINTEXT DISK RESIDUE</text>
</svg>
`);

export const MOCK_PHOTO_CHANNEL_BANNER = svgToDataUri(`
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 920 440" width="920" height="440">
  <defs>
    <linearGradient id="chBg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#091a24"/>
      <stop offset="55%" stop-color="#0e3640"/>
      <stop offset="100%" stop-color="#0b1f27"/>
    </linearGradient>
  </defs>
  <rect width="920" height="440" fill="url(#chBg)"/>
  <path d="M0 320 Q 240 240 460 290 T 920 230 L 920 440 L 0 440 Z" fill="#3390ec" fill-opacity="0.16"/>
  <path d="M0 360 Q 290 300 540 340 T 920 300 L 920 440 L 0 440 Z" fill="#53a6f5" fill-opacity="0.12"/>
  <text x="64" y="138" fill="#a9d1f9" font-family="ui-monospace, SFMono-Regular, monospace" font-size="15" letter-spacing="3">TDLIB 1.8.71 · DIRECT FFI</text>
  <text x="64" y="198" fill="#f0fdfa" font-family="-apple-system, BlinkMacSystemFont, sans-serif" font-size="40" font-weight="700">Streaming Drafts &amp; Bot Topics</text>
  <text x="64" y="246" fill="#99f6e4" fill-opacity="0.82" font-family="-apple-system, BlinkMacSystemFont, sans-serif" font-size="19">Zero-flicker pending text updates, encrypted local storage, native desktop chrome.</text>
</svg>
`);

export const MOCK_STICKER_SEAL = svgToDataUri(`
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 220 220" width="220" height="220">
  <defs>
    <linearGradient id="stG" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#53a6f5"/>
      <stop offset="100%" stop-color="#1c6ec2"/>
    </linearGradient>
  </defs>
  <rect x="20" y="20" width="180" height="180" rx="46" fill="#0b242c" stroke="url(#stG)" stroke-width="5"/>
  <path d="M68 68 V152 M152 68 V152 M68 110 H152" stroke="#a9d1f9" stroke-width="14" stroke-linecap="round"/>
  <path d="M88 86 L132 134" stroke="#99f6e4" stroke-width="4" stroke-linecap="round" opacity="0.6"/>
</svg>
`);

// Minimal valid silent 1-second mono PCM WAV data URI for offline audio playback testing.
export const MOCK_VOICE_AUDIO_URI =
  "data:audio/wav;base64,UklGRigAAABXQVZFZm10IBIAAAABAAEARKwAAIhYAQACABAAAABkYXRhAgAAAAEA";

export const MOCK_SECRET_VAULT_BYTES_BY_ID: Record<string, string> = {
  "secret-1002-file-8802": MOCK_PHOTO_SECRET_BLUEPRINT,
};
