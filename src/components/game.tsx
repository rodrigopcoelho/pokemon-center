import { useState } from "react";
import { Link } from "react-router-dom";
import { CheckCircle2, Heart, Star, Trophy } from "lucide-react";
import { art } from "../lib/api";
import { platformLabel, platformShort, roman } from "../lib/format";
import type { Game, RaGameProgress } from "../lib/types";
import { Badge, cn } from "./ui";

/** Box art, or an original generated cover when no art is available. */
export function GameCover({ game, className, rounded = "rounded-2xl" }: { game: Game; className?: string; rounded?: string }) {
  const [failed, setFailed] = useState(false);
  const accent = game.accent ?? "#6b7899";
  if (!failed && !game.missing) {
    return (
      <div className={cn("relative overflow-hidden bg-[var(--surface-2)]", rounded, className)}>
        <img
          src={art.game(game.id)}
          alt=""
          loading="lazy"
          onError={() => setFailed(true)}
          className="h-full w-full object-cover"
          draggable={false}
        />
      </div>
    );
  }
  const name = game.title.replace(/^Pokémon:?\s*/, "");
  return (
    <div
      className={cn("relative flex flex-col justify-between overflow-hidden p-4 text-white", rounded, className)}
      style={{ background: `linear-gradient(150deg, ${accent} 0%, color-mix(in oklab, ${accent} 60%, #0d1328) 100%)` }}
    >
      <div
        className="absolute inset-0 opacity-[0.12]"
        style={{ backgroundImage: "radial-gradient(circle at 20% 20%, white 2px, transparent 2.5px)", backgroundSize: "22px 22px" }}
      />
      <div className="absolute -right-10 -top-10 h-40 w-40 rounded-full border-[18px] border-white/12" />
      <div className="relative text-[11px] font-black uppercase tracking-[0.2em] text-white/80">{platformShort[game.platform]}</div>
      <div className="relative">
        <div className="text-[11px] font-extrabold uppercase tracking-widest text-white/75">Pokémon</div>
        <div className="text-2xl font-black leading-tight drop-shadow-sm">{name}</div>
        {game.generation && <div className="mt-1 text-xs font-bold text-white/80">Generation {roman(game.generation)}</div>}
      </div>
    </div>
  );
}

export function GameCard({
  game,
  ra,
  onToggleFavorite,
  compact,
}: {
  game: Game;
  ra?: RaGameProgress;
  onToggleFavorite?: (g: Game) => void;
  compact?: boolean;
}) {
  return (
    <div className="pc-pop-in group relative">
      <Link
        to={`/games/${game.id}`}
        data-focus-card
        className={cn(
          "block overflow-hidden rounded-3xl border border-[var(--line)] bg-[var(--surface)] shadow-[var(--shadow-card)] transition duration-200 hover:-translate-y-1 hover:shadow-[var(--shadow-lift)]",
          game.missing && "opacity-60",
        )}
      >
        <GameCover game={game} className={compact ? "aspect-[4/3]" : "aspect-square"} rounded="rounded-none" />
        <div className="space-y-2 p-4">
          <div className="line-clamp-1 text-[17px] font-black leading-tight">{game.title}</div>
          <div className="flex flex-wrap items-center gap-1.5">
            {game.hack ? <Badge tone="gold">ROM hack</Badge> : <Badge tone="red">{game.year ?? "—"}</Badge>}
            {game.generation && <Badge tone="navy">Gen {roman(game.generation)}</Badge>}
            <Badge>{platformShort[game.platform]}</Badge>
          </div>
          <div className="flex items-center gap-3 text-xs font-bold text-[var(--ink-soft)]">
            {ra ? (
              <span className="inline-flex items-center gap-1">
                <Trophy size={14} className="text-gold-400" />
                {ra.earned}/{ra.total}
              </span>
            ) : game.raGameId ? (
              <span className="inline-flex items-center gap-1">
                <Trophy size={14} /> Linked
              </span>
            ) : null}
            {game.completed && (
              <span className="inline-flex items-center gap-1 text-mint-600">
                <CheckCircle2 size={14} /> Completed
              </span>
            )}
            {game.missing && <span className="text-red-500">ROM missing</span>}
            {!game.identified && !game.missing && <span className="text-gold-600">Unidentified</span>}
          </div>
        </div>
      </Link>
      {onToggleFavorite && (
        <button
          onClick={() => onToggleFavorite(game)}
          aria-label={game.favorite ? "Remove from favorites" : "Add to favorites"}
          aria-pressed={game.favorite}
          className={cn(
            "absolute right-3 top-3 grid h-11 w-11 place-items-center rounded-full backdrop-blur transition",
            game.favorite ? "bg-red-500 text-white" : "bg-white/80 text-navy-500 dark:bg-navy-900/70 dark:text-cream-100",
          )}
        >
          <Heart size={20} fill={game.favorite ? "currentColor" : "none"} />
        </button>
      )}
    </div>
  );
}

export function GameRow({ game, ra }: { game: Game; ra?: RaGameProgress }) {
  return (
    <Link
      to={`/games/${game.id}`}
      className="flex items-center gap-4 rounded-2xl border border-[var(--line)] bg-[var(--surface)] p-3 pr-5 transition hover:bg-[var(--surface-2)]"
    >
      <GameCover game={game} className="h-16 w-16 shrink-0" rounded="rounded-xl" />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate text-[17px] font-black">{game.title}</span>
          {game.favorite && <Heart size={16} className="shrink-0 text-red-500" fill="currentColor" />}
          {game.completed && <Star size={16} className="shrink-0 text-gold-400" fill="currentColor" />}
        </div>
        <div className="truncate text-sm text-[var(--ink-soft)]">
          {game.hack ? `ROM hack of ${game.baseTitle ?? "an unknown game"}` : platformLabel[game.platform]} · {game.region ?? "Unknown region"} ·{" "}
          {game.fileName}
        </div>
      </div>
      <div className="hidden items-center gap-2 sm:flex">
        {ra && (
          <Badge tone="gold">
            <Trophy size={12} /> {ra.earned}/{ra.total}
          </Badge>
        )}
        {game.generation && <Badge tone="navy">Gen {roman(game.generation)}</Badge>}
        {game.hack ? <Badge tone="gold">ROM hack</Badge> : <Badge tone="red">{game.year ?? "—"}</Badge>}
      </div>
    </Link>
  );
}
