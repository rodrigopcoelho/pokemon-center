import type { Game, Platform } from "./types";

export const platformLabel: Record<Platform, string> = {
  gameBoy: "Game Boy",
  gameBoyColor: "Game Boy Color",
  gameBoyAdvance: "Game Boy Advance",
  nintendoDs: "Nintendo DS",
  nintendo3ds: "Nintendo 3DS",
  nintendoSwitch: "Nintendo Switch",
  other: "Other",
};

export const platformShort: Record<Platform, string> = {
  gameBoy: "GB",
  gameBoyColor: "GBC",
  gameBoyAdvance: "GBA",
  nintendoDs: "DS",
  nintendo3ds: "3DS",
  nintendoSwitch: "Switch",
  other: "Other",
};

export const roman = (n: number | null | undefined) =>
  n ? ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"][n] ?? String(n) : "?";

export function duration(seconds: number): string {
  if (!seconds) return "—";
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  if (h === 0) return `${m} min`;
  return `${h} h ${m.toString().padStart(2, "0")} min`;
}

export function playTime(minutes: number): string {
  return `${Math.floor(minutes / 60)}:${(minutes % 60).toString().padStart(2, "0")}`;
}

export function relativeTime(iso: string | null | undefined): string {
  if (!iso) return "Never";
  const t = new Date(iso).getTime();
  if (Number.isNaN(t)) return iso;
  const diff = (Date.now() - t) / 1000;
  if (diff < 60) return "Just now";
  if (diff < 3600) return `${Math.floor(diff / 60)} min ago`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} h ago`;
  if (diff < 86400 * 7) return `${Math.floor(diff / 86400)} days ago`;
  return new Date(t).toLocaleDateString(undefined, { year: "numeric", month: "short", day: "numeric" });
}

export function dateTime(iso: string | null | undefined): string {
  if (!iso) return "—";
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(v < 10 ? 1 : 0)} ${units[i]}`;
}

export const dexNo = (n: number) => `#${n.toString().padStart(4, "0")}`;

export const typeColor: Record<string, string> = {
  Normal: "#A8A77A",
  Fire: "#EE8130",
  Water: "#6390F0",
  Electric: "#E5C531",
  Grass: "#7AC74C",
  Ice: "#96D9D6",
  Fighting: "#C22E28",
  Poison: "#A33EA1",
  Ground: "#E2BF65",
  Flying: "#A98FF3",
  Psychic: "#F95587",
  Bug: "#A6B91A",
  Rock: "#B6A136",
  Ghost: "#735797",
  Dragon: "#6F35FC",
  Dark: "#705746",
  Steel: "#B7B7CE",
  Fairy: "#D685AD",
};

export const ALL_TYPES = Object.keys(typeColor);

export function greeting(): string {
  const h = new Date().getHours();
  if (h < 5) return "Burning the midnight oil";
  if (h < 12) return "Good morning";
  if (h < 18) return "Good afternoon";
  return "Good evening";
}

const GEN7: string[] = ["gen7SunMoon", "gen7UltraSunUltraMoon"];

/** Why the app won't write this game's save (mirrors the backend rules), or null. */
export function saveReadOnlyReason(g: Game): string | null {
  if (!g.saveFamily) return "Saves for this game can't be read yet.";
  if (GEN7.includes(g.saveFamily)) return "Generation VII saves are read-only.";
  if (g.hack && g.hackSaveFormat === "modified") return `${g.hack} changes the save format (read-only).`;
  if (g.hack && !g.hackTransfers) return "ROM hack: transfers are off until you enable them in Setup.";
  return null;
}
