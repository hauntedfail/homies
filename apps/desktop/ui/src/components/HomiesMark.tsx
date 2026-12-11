import { useId, useMemo } from "react";
import brandLogoRaw from "../../../../../assets/brand/homies-logo.svg?raw";

interface HomiesMarkProps {
  size?: number;
}

const BRAND_VIEW_BOX =
  brandLogoRaw.match(/<svg\b[^>]*\bviewBox="([^"]+)"/i)?.[1] ?? "0 0 48 48";
const BRAND_INNER = brandLogoRaw
  .replace(/^[\s\S]*?<svg\b[^>]*>/i, "")
  .replace(/<\/svg>\s*$/i, "")
  .trim();

function scopeSvgIds(markup: string, uid: string): string {
  return markup
    .replace(/\bid="([^"]+)"/g, `id="$1-${uid}"`)
    .replace(/\burl\(#([^)]+)\)/g, `url(#$1-${uid})`)
    .replace(/\bhref="#([^"]+)"/g, `href="#$1-${uid}"`);
}

export function HomiesMark({ size = 30 }: HomiesMarkProps) {
  const uid = useId().replace(/[^a-zA-Z0-9_-]/g, "");
  const scopedMarkup = useMemo(() => scopeSvgIds(BRAND_INNER, uid), [uid]);

  return (
    <svg
      width={size}
      height={size}
      viewBox={BRAND_VIEW_BOX}
      fill="none"
      role="img"
      aria-label="Homies mark"
      dangerouslySetInnerHTML={{ __html: scopedMarkup }}
    />
  );
}
