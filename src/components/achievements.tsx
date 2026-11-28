import { useState } from "react";
import { ExternalLink, Lock, RefreshCw, Trophy } from "lucide-react";
import { api } from "../lib/api";
import { Badge, Button, Card, Notice, Progress, Segmented, cn } from "./ui";
import { dateTime } from "../lib/format";
import type { RaGameProgress } from "../lib/types";

export const badgeUrl = (badge: string, locked: boolean) =>
  `https://media.retroachievements.org/Badge/${badge}${locked ? "_lock" : ""}.png`;

export function AchievementsPanel({
  progress,
  onRefresh,
  refreshing,
}: {
  progress: RaGameProgress;
  onRefresh?: () => void;
  refreshing?: boolean;
}) {
  const [filter, setFilter] = useState<"all" | "unlocked" | "locked">("all");
  const list = progress.achievements.filter((a) => (filter === "all" ? true : filter === "unlocked" ? !!a.earnedAt : !a.earnedAt));
  return (
    <div className="space-y-5">
      <Card className="flex flex-wrap items-center gap-6 p-6">
        <div className="grid h-16 w-16 place-items-center rounded-2xl bg-gold-100 text-gold-600 dark:bg-gold-600/20">
          <Trophy size={30} />
        </div>
        <div className="min-w-[220px] flex-1">
          <div className="text-sm font-extrabold uppercase tracking-wide text-[var(--ink-faint)]">{progress.title}</div>
          <div className="text-3xl font-black">
            {progress.earned} <span className="text-[var(--ink-faint)]">/ {progress.total}</span>
          </div>
          <Progress value={progress.completion} tone="gold" className="mt-2 h-3" />
          <div className="mt-2 text-sm text-[var(--ink-soft)]">
            {progress.completion.toFixed(0)}% complete · {progress.pointsEarned} / {progress.pointsTotal} points
            {progress.earnedHardcore > 0 && ` · ${progress.earnedHardcore} hardcore`}
          </div>
        </div>
        <div className="flex flex-col gap-2">
          <Button size="sm" icon={<ExternalLink size={16} />} onClick={() => api.openExternal(progress.url)}>
            RetroAchievements page
          </Button>
          {onRefresh && (
            <Button size="sm" variant="ghost" icon={<RefreshCw size={16} className={refreshing ? "animate-spin" : ""} />} onClick={onRefresh} disabled={refreshing}>
              Refresh
            </Button>
          )}
        </div>
      </Card>
      {progress.matchMethod === "title" && (
        <Notice tone="gold">
          This game was matched to RetroAchievements by title because its ROM hash was not found. If the set looks wrong, set the
          RetroAchievements game ID manually in the game's Setup tab.
        </Notice>
      )}
      <div className="flex items-center justify-between">
        <Segmented
          value={filter}
          onChange={setFilter}
          options={[
            { value: "all", label: `All (${progress.total})` },
            { value: "unlocked", label: `Unlocked (${progress.earned})` },
            { value: "locked", label: `Locked (${progress.total - progress.earned})` },
          ]}
        />
        <div className="text-xs text-[var(--ink-faint)]">Updated {dateTime(progress.fetchedAt)}</div>
      </div>
      <div className="grid gap-3 md:grid-cols-2">
        {list.map((a) => (
          <div
            key={a.id}
            className={cn("flex gap-4 rounded-2xl border border-[var(--line)] bg-[var(--surface)] p-3.5", !a.earnedAt && "opacity-75")}
          >
            <div className="relative h-16 w-16 shrink-0 overflow-hidden rounded-xl bg-[var(--surface-2)]">
              <img src={badgeUrl(a.badge, !a.earnedAt)} alt="" className="h-full w-full" loading="lazy" />
              {!a.earnedAt && (
                <span className="absolute bottom-1 right-1 grid h-5 w-5 place-items-center rounded-full bg-navy-800 text-white">
                  <Lock size={11} />
                </span>
              )}
            </div>
            <div className="min-w-0">
              <div className="flex items-center gap-2">
                <span className="font-black">{a.title}</span>
                <Badge tone={a.earnedAt ? "gold" : "neutral"}>{a.points} pts</Badge>
              </div>
              <div className="text-sm text-[var(--ink-soft)]">{a.description}</div>
              {a.earnedAt && (
                <div className="mt-1 text-xs font-bold text-mint-600">
                  Unlocked {a.earnedAt}
                  {a.earnedHardcore && " · Hardcore"}
                </div>
              )}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}
