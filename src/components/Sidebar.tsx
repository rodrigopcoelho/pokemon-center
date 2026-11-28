import { NavLink } from "react-router-dom";
import { ArrowLeftRight, BookOpen, Gamepad2, Home, Settings, Trophy, Archive, Play } from "lucide-react";
import { Emblem } from "./brand";
import { cn } from "./ui";
import { useStore } from "../lib/store";

export const NAV = [
  { to: "/", label: "Home", icon: Home },
  { to: "/games", label: "My Games", icon: Gamepad2 },
  { to: "/pokedex", label: "Pokédex", icon: BookOpen },
  { to: "/vault", label: "Pokémon Vault", icon: Archive },
  { to: "/transfer", label: "Transfers", icon: ArrowLeftRight },
  { to: "/achievements", label: "Achievements", icon: Trophy },
  { to: "/settings", label: "Settings", icon: Settings },
] as const;

export function Sidebar() {
  const { runningGameId, games, info } = useStore();
  const running = games?.find((g) => g.id === runningGameId);
  return (
    <aside className="relative flex w-[232px] shrink-0 flex-col bg-navy-800 text-cream-50 dark:bg-navy-950">
      <div className="pc-roof relative px-5 pb-5 pt-6">
        <div className="flex items-center gap-3">
          <Emblem size={44} />
          <div className="leading-tight">
            <div className="text-[11px] font-extrabold uppercase tracking-[0.2em] text-white/75">Pokémon</div>
            <div className="text-xl font-black tracking-tight text-white">Center</div>
          </div>
        </div>
        <div className="absolute inset-x-0 -bottom-3 h-3 bg-[radial-gradient(circle_at_14px_0,var(--color-red-600)_12px,transparent_13px)] bg-[length:28px_12px]" />
      </div>
      <nav className="mt-6 flex flex-1 flex-col gap-1 px-3" aria-label="Main">
        {NAV.map(({ to, label, icon: Icon }) => (
          <NavLink
            key={to}
            to={to}
            end={to === "/"}
            className={({ isActive }) =>
              cn(
                "group flex h-[52px] items-center gap-3.5 rounded-2xl px-4 text-[15px] font-extrabold transition",
                isActive ? "bg-cream-50 text-navy-800 shadow-[0_3px_0_rgb(0_0_0/0.25)]" : "text-cream-200/80 hover:bg-white/8 hover:text-white",
              )
            }
          >
            {({ isActive }) => (
              <>
                <Icon size={22} className={isActive ? "text-red-500" : ""} strokeWidth={2.4} />
                {label}
              </>
            )}
          </NavLink>
        ))}
      </nav>
      <div className="space-y-3 p-4">
        {running && (
          <NavLink to={`/games/${running.id}`} className="flex items-center gap-3 rounded-2xl bg-mint-600/90 px-3 py-3 text-sm font-bold text-white">
            <span className="pc-pulse grid h-8 w-8 shrink-0 place-items-center rounded-full bg-white/20">
              <Play size={16} fill="currentColor" />
            </span>
            <span className="min-w-0">
              <span className="block text-[11px] uppercase tracking-wide text-white/80">Now playing</span>
              <span className="block truncate">{running.title}</span>
            </span>
          </NavLink>
        )}
        <div className="px-2 text-[11px] font-semibold text-cream-200/45">
          v{info?.version ?? "…"} · L1 / R1 to switch sections
        </div>
      </div>
    </aside>
  );
}

export function PageHeader({
  title,
  subtitle,
  actions,
  eyebrow,
}: {
  title: React.ReactNode;
  subtitle?: React.ReactNode;
  actions?: React.ReactNode;
  eyebrow?: React.ReactNode;
}) {
  return (
    <header className="mb-7 flex flex-wrap items-end justify-between gap-4">
      <div className="min-w-0">
        {eyebrow && <div className="mb-1 text-xs font-extrabold uppercase tracking-[0.18em] text-red-500">{eyebrow}</div>}
        <h1 className="text-[34px] font-black leading-tight tracking-tight">{title}</h1>
        {subtitle && <p className="mt-1 text-[15px] text-[var(--ink-soft)]">{subtitle}</p>}
      </div>
      {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
    </header>
  );
}
