import { useEffect, useRef } from "react";

interface TypingIndicatorProps {
  active: boolean;
  label?: string | null;
  /** `header` sits on the chat meta line; `row` replaces a chat list preview. */
  variant?: "header" | "row";
}

const DOT_COUNT = 3;
const CANVAS_W = 32;
const CANVAS_H = 16;
const PERIOD_MS = 2400;

interface Layer {
  count: number;
  size: number;
  alpha: number;
  speed: number;
  spread: number;
  color: string;
}

/** Three depth planes: far dust, mid sand, near sharp grains. */
const LAYERS: Layer[] = [
  { count: 25, size: 1.0, alpha: 0.5, speed: 0.55, spread: 0.72, color: "15, 118, 110" },
  { count: 32, size: 1.35, alpha: 0.85, speed: 1, spread: 0.38, color: "20, 184, 166" },
  { count: 15, size: 1.9, alpha: 1, speed: 1.35, spread: 0.12, color: "94, 234, 212" },
];
const GLINT = "230, 255, 250";

interface Particle {
  dot: number;
  layer: number;
  angle: number;
  radius: number;
  phase: number;
  size: number;
  glints: boolean;
}

function clamp01(value: number): number {
  return value < 0 ? 0 : value > 1 ? 1 : value;
}

function smoothstep(edge0: number, edge1: number, value: number): number {
  const t = clamp01((value - edge0) / (edge1 - edge0 || 1));
  return t * t * (3 - 2 * t);
}

function rand(seed: number, offset: number): number {
  const value = Math.sin(seed + offset * 12.9898) * 43758.5453;
  return value - Math.floor(value);
}

function makeParticles(): Particle[] {
  const particles: Particle[] = [];
  LAYERS.forEach((layer, layerIndex) => {
    for (let index = 0; index < layer.count; index += 1) {
      const seed = layerIndex * 7919 + index * 131;
      particles.push({
        dot: index % DOT_COUNT,
        layer: layerIndex,
        angle: rand(seed, 1) * Math.PI * 2,
        radius: 0.1 + rand(seed, 2) * 0.9,
        phase: rand(seed, 3),
        size: 0.78 + rand(seed, 4) * 0.44,
        // Only a sparse minority ever catches the grazing light.
        glints: layerIndex > 0 && rand(seed, 5) > 0.82,
      });
    }
  });
  return particles;
}

/** A pre-baked grain stamp; blur is baked into the gradient, never shadowBlur. */
function grainSprite(layer: Layer): HTMLCanvasElement {
  const size = 16;
  const sprite = document.createElement("canvas");
  sprite.width = size;
  sprite.height = size;
  const ctx = sprite.getContext("2d");
  if (ctx) {
    const gradient = ctx.createRadialGradient(8, 8, 0, 8, 8, 7.5);
    gradient.addColorStop(0, `rgba(${layer.color}, ${Math.min(1, layer.alpha + 0.2)})`);
    gradient.addColorStop(layer.spread, `rgba(${layer.color}, ${layer.alpha * 0.55})`);
    gradient.addColorStop(1, `rgba(${layer.color}, 0)`);
    ctx.fillStyle = gradient;
    ctx.fillRect(0, 0, size, size);
  }
  return sprite;
}

function glintSprite(): HTMLCanvasElement {
  const sprite = document.createElement("canvas");
  sprite.width = 16;
  sprite.height = 16;
  const ctx = sprite.getContext("2d");
  if (ctx) {
    const gradient = ctx.createRadialGradient(8, 8, 0, 8, 8, 6);
    gradient.addColorStop(0, `rgba(${GLINT}, 1)`);
    gradient.addColorStop(0.4, `rgba(${GLINT}, 0.45)`);
    gradient.addColorStop(1, `rgba(${GLINT}, 0)`);
    ctx.fillStyle = gradient;
    ctx.fillRect(0, 0, 16, 16);
  }
  return sprite;
}

function prefersReducedMotion(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

function displayLabel(label?: string | null): string {
  const text = label?.trim();
  if (!text || text === "RUNNING" || text === "WAITING") return "Thinking…";
  return text;
}

export function TypingIndicator({ active, label, variant = "header" }: TypingIndicatorProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const text = displayLabel(label);

  useEffect(() => {
    if (!active) return;
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.round(CANVAS_W * dpr);
    canvas.height = Math.round(CANVAS_H * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

    const sprites = LAYERS.map(grainSprite);
    const glint = glintSprite();
    const particles = makeParticles();
    const reduced = prefersReducedMotion();

    if (reduced) {
      // A static blue-green motif, with the breath left to CSS.
      ctx.clearRect(0, 0, CANVAS_W, CANVAS_H);
      for (let dot = 0; dot < DOT_COUNT; dot += 1) {
        const x = 6 + dot * 10;
        ctx.globalAlpha = 0.9;
        ctx.drawImage(sprites[2], x - 3, CANVAS_H / 2 - 3, 6, 6);
        ctx.globalAlpha = 0.35;
        ctx.drawImage(sprites[0], x - 5, CANVAS_H / 2 - 5, 10, 10);
      }
      ctx.globalAlpha = 1;
      return;
    }

    let frame = 0;
    const started = performance.now();
    const paint = (now: number) => {
      ctx.clearRect(0, 0, CANVAS_W, CANVAS_H);
      ctx.globalCompositeOperation = "lighter";

      const elapsed = now - started;
      const cycle = (elapsed % PERIOD_MS) / PERIOD_MS;
      // A grazing light band trails the erosion front, as in the reference film.
      const band = -10 + (cycle % 1) * 52;

      for (const particle of particles) {
        const layer = LAYERS[particle.layer];
        // Each dot runs a third of a cycle behind the previous one: one dot is
        // always solid, so a persistent indicator never blinks out mid-wave.
        const local = (cycle + particle.dot * 0.34) % 1;
        const birth = particle.phase * 0.04;
        const gather = smoothstep(0.01 + birth, 0.2 + birth, local);
        const release = smoothstep(0.68 + birth, 0.94 + birth, local);
        // Critically damped: grains settle onto the dot, they never spring back.
        const presence = gather * (1 - release);

        const centerX = 6 + particle.dot * 10;
        const centerY = CANVAS_H / 2;
        const drift = now * 0.00035 * layer.speed;

        const ring = 0.9 + particle.radius * 0.9;
        const nearX = centerX + Math.cos(particle.angle + drift) * ring;
        const nearY = centerY + Math.sin(particle.angle + drift) * ring * 0.72;

        const farX =
          centerX +
          Math.cos(particle.angle * 1.6 + drift * 0.7) * (3.6 + particle.radius * 3.2);
        const farY =
          centerY +
          Math.sin(particle.angle * 1.3 + drift * 0.8) * (1.4 + particle.radius * 1.1) -
          0.8;

        const x = farX + (nearX - farX) * presence;
        const y = farY + (nearY - farY) * presence;
        const shimmer = 0.9 + 0.1 * Math.sin(now * 0.0028 + particle.phase * 6.28);
        const alpha = layer.alpha * (0.3 + 0.7 * presence) * shimmer;
        const size = layer.size * particle.size * (0.78 + 0.45 * presence);
        if (alpha <= 0.02) continue;

        ctx.globalAlpha = Math.min(1, alpha);
        const sprite = sprites[particle.layer];
        ctx.drawImage(sprite, x - size / 2, y - size / 2, size, size);

        if (particle.glints && presence > 0.35) {
          const bandGlow = Math.exp(-Math.pow((x - band) / 5.5, 2));
          const flicker = Math.max(0, Math.sin(now * 0.004 + particle.phase * 9.4));
          const flash = bandGlow * flicker;
          if (flash > 0.72) {
            const strength = (flash - 0.72) / 0.28;
            ctx.globalAlpha = strength * 0.9;
            const glow = 2.4 + strength * 1.6;
            ctx.drawImage(glint, x - glow / 2, y - glow / 2, glow, glow);
          }
        }
      }

      // A faint settled core keeps the three dots legible between waves.
      for (let dot = 0; dot < DOT_COUNT; dot += 1) {
        const local = (cycle + dot * 0.34) % 1;
        const settled =
          smoothstep(0.12, 0.28, local) * (1 - smoothstep(0.62, 0.78, local));
        // A floor keeps the trio legible even while its grains are in flight.
        ctx.globalAlpha = 0.14 + settled * 0.45;
        ctx.drawImage(sprites[1], 6 + dot * 10 - 3.4, CANVAS_H / 2 - 3.4, 6.8, 6.8);
      }

      ctx.globalAlpha = 1;
      ctx.globalCompositeOperation = "source-over";
      frame = window.requestAnimationFrame(paint);
    };

    frame = window.requestAnimationFrame(paint);
    return () => window.cancelAnimationFrame(frame);
  }, [active]);

  if (!active) return null;

  return (
    <span
      className={`typing-indicator typing-indicator-${variant}`}
      role="status"
      aria-live="polite"
      aria-label={text}
      data-testid="typing-indicator"
    >
      <canvas
        ref={canvasRef}
        className="typing-sand"
        data-reduced={prefersReducedMotion() ? "true" : undefined}
        width={CANVAS_W}
        height={CANVAS_H}
        aria-hidden="true"
      />
      <span className="typing-label">{text}</span>
    </span>
  );
}
