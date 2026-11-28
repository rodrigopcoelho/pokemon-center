// Original Pokémon Center emblem and decorative pieces (no game artwork).
import { cn } from "./ui";

export function Emblem({ size = 40, className }: { size?: number; className?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" className={className} aria-hidden>
      <circle cx="32" cy="32" r="29" fill="#FFFDF8" stroke="#1D2A4D" strokeWidth="4" />
      <path
        d="M27 15h10v12h12v10H37v12H27V37H15V27h12z"
        fill="#E3463B"
        stroke="#1D2A4D"
        strokeWidth="3"
        strokeLinejoin="round"
      />
    </svg>
  );
}

export function EggIcon({ size = 56, className }: { size?: number; className?: string }) {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" className={className} aria-label="Egg">
      <path d="M32 6c11 0 21 18 21 32 0 12-9 20-21 20S11 50 11 38C11 24 21 6 32 6z" fill="#FBF3E0" stroke="#C9B48F" strokeWidth="2.5" />
      <circle cx="24" cy="30" r="5" fill="#9FD59F" />
      <circle cx="40" cy="24" r="4" fill="#9FD59F" />
      <circle cx="38" cy="44" r="6" fill="#9FD59F" />
      <circle cx="22" cy="46" r="3" fill="#9FD59F" />
    </svg>
  );
}

/** Small decorative roof stripes used in hero headers. */
export function RoofStripes({ className }: { className?: string }) {
  return (
    <div className={cn("pointer-events-none absolute inset-x-0 top-0 h-3 overflow-hidden", className)} aria-hidden>
      <div className="h-full w-full bg-[repeating-linear-gradient(90deg,var(--color-red-500)_0_28px,var(--color-red-600)_28px_56px)]" />
    </div>
  );
}
