import { useState } from "react";
import { Sparkles } from "lucide-react";
import { art } from "../lib/api";
import { dexNo, typeColor } from "../lib/format";
import type { Pokemon } from "../lib/types";
import { EggIcon } from "./brand";
import { cn } from "./ui";

export function Sprite({
  dex,
  shiny,
  egg,
  size = 72,
  official,
  silhouette,
  className,
}: {
  dex: number;
  shiny?: boolean;
  egg?: boolean;
  size?: number;
  official?: boolean;
  silhouette?: boolean;
  className?: string;
}) {
  const [failed, setFailed] = useState(false);
  if (egg) return <EggIcon size={size * 0.8} className={className} />;
  if (failed || !dex) {
    return (
      <div
        className={cn("grid place-items-center rounded-full bg-[var(--surface-2)] font-black text-[var(--ink-faint)]", className)}
        style={{ width: size * 0.7, height: size * 0.7 }}
      >
        ?
      </div>
    );
  }
  return (
    <img
      src={official ? art.official(dex, shiny) : art.sprite(dex, shiny)}
      alt=""
      width={size}
      height={size}
      loading="lazy"
      draggable={false}
      onError={() => setFailed(true)}
      className={cn(!official && "pixelated", silhouette && "brightness-0 opacity-20 dark:invert dark:opacity-15", className)}
      style={{ width: size, height: size }}
    />
  );
}

export function TypeBadge({ type, small }: { type: string; small?: boolean }) {
  return (
    <span
      className={cn("inline-flex items-center rounded-full font-extrabold uppercase tracking-wide text-white", small ? "px-2 py-px text-[10px]" : "px-2.5 py-0.5 text-xs")}
      style={{ background: typeColor[type] ?? "#888", textShadow: "0 1px 0 rgb(0 0 0 / 0.25)" }}
    >
      {type}
    </span>
  );
}

export function GenderMark({ g }: { g: Pokemon["gender"] }) {
  if (g === "genderless") return null;
  return <span className={g === "male" ? "text-sky-500" : "text-red-400"}>{g === "male" ? "♂" : "♀"}</span>;
}

export function ShinyMark({ className }: { className?: string }) {
  return <Sparkles size={16} className={cn("text-gold-400", className)} fill="currentColor" aria-label="Shiny" />;
}

/** Card used in grids of individual Pokémon. */
export function PokemonTile({
  p,
  sub,
  onClick,
  selected,
  dim,
}: {
  p: Pokemon;
  sub?: React.ReactNode;
  onClick?: () => void;
  selected?: boolean;
  dim?: boolean;
}) {
  return (
    <button
      onClick={onClick}
      data-focus-card
      className={cn(
        "relative flex w-full flex-col items-center rounded-3xl border bg-[var(--surface)] px-3 pb-3 pt-2 text-center shadow-[var(--shadow-card)] transition duration-150 hover:-translate-y-0.5 hover:shadow-[var(--shadow-lift)]",
        selected ? "border-red-400 ring-2 ring-red-400" : "border-[var(--line)]",
        dim && "opacity-45",
      )}
    >
      {p.shiny && <ShinyMark className="absolute right-3 top-3" />}
      <span className="absolute left-3 top-2.5 text-[11px] font-extrabold text-[var(--ink-faint)]">{dexNo(p.species)}</span>
      <Sprite dex={p.species} shiny={p.shiny} egg={p.isEgg} size={84} />
      <div className="flex max-w-full items-center gap-1 truncate text-[15px] font-black">
        <span className="truncate">{p.nickname}</span>
        {!p.isEgg && <GenderMark g={p.gender} />}
      </div>
      <div className="text-xs font-bold text-[var(--ink-soft)]">{p.isEgg ? "Egg" : `Lv. ${p.level} · ${p.speciesName}`}</div>
      {sub && <div className="mt-1 w-full truncate text-[11px] font-semibold text-[var(--ink-faint)]">{sub}</div>}
    </button>
  );
}

/** Compact square slot for PC-box style grids. */
export function BoxSlot({
  p,
  onClick,
  selected,
  label,
  disabled,
}: {
  p: Pokemon | null;
  onClick?: () => void;
  selected?: boolean;
  label?: string;
  disabled?: boolean;
}) {
  return (
    <button
      onClick={onClick}
      disabled={disabled}
      aria-label={p ? `${p.nickname}, ${p.speciesName}, level ${p.level}` : label ?? "Empty slot"}
      className={cn(
        "relative grid aspect-square place-items-center rounded-2xl border transition",
        p ? "border-[var(--line)] bg-[var(--surface)] hover:bg-sky-100 dark:hover:bg-sky-500/15" : "border-dashed border-[var(--line)] bg-transparent",
        selected && "border-red-400 bg-red-50 ring-2 ring-red-400 dark:bg-red-700/20",
        disabled && "opacity-40",
      )}
    >
      {p && (
        <>
          <Sprite dex={p.species} shiny={p.shiny} egg={p.isEgg} size={64} />
          {p.shiny && <ShinyMark className="absolute right-1.5 top-1.5" />}
          <span className="absolute bottom-1 left-1/2 -translate-x-1/2 rounded-full bg-[var(--surface-2)] px-1.5 text-[10px] font-extrabold text-[var(--ink-soft)]">
            {p.isEgg ? "Egg" : `Lv${p.level}`}
          </span>
        </>
      )}
    </button>
  );
}
