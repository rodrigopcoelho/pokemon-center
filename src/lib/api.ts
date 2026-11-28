// The single IPC surface between the UI and the Rust backend.
import { invoke, convertFileSrc } from "@tauri-apps/api/core";
import type * as T from "./types";

const call = <R>(cmd: string, args?: Record<string, unknown>) => invoke<R>(cmd, args);

export const api = {
  // App
  appInfo: () => call<T.AppInfo>("get_app_info"),
  settings: () => call<T.Settings>("get_settings"),
  saveSettings: (settings: T.Settings) => call<T.Settings>("save_settings", { settings }),
  emulatorConfig: () => call<T.EmulatorConfig>("get_emulator_config"),
  saveEmulatorConfig: (config: T.EmulatorConfig) => call<T.EmulatorConfig>("save_emulator_config", { config }),
  setLibraryLocation: (path: string | null) => call<string>("set_library_location", { path }),
  species: () => call<T.SpeciesInfo[]>("get_species_list"),
  diagnostics: () => call<T.Diagnostics>("get_diagnostics"),
  checkDatabase: () => call<string>("check_database"),
  backupDatabase: () => call<string>("backup_database"),
  /** Validated in Rust: only folders inside the Pokémon Center folder. */
  openFolder: (path: string) => call<void>("open_folder", { path }),
  revealPath: (path: string) => call<void>("reveal_path", { path }),
  /** Validated in Rust: allowlisted HTTPS sites only. */
  openExternal: (url: string) => call<void>("open_external", { url }),

  // Library
  rescan: () => call<T.ScanReport>("rescan_library"),
  games: () => call<T.Game[]>("list_games"),
  catalog: () => call<T.CatalogEntry[]>("list_catalog"),
  hackCatalog: () => call<T.HackEntry[]>("list_hack_catalog"),
  gameDetail: (id: string) => call<T.GameDetail>("get_game_detail", { id }),
  setFavorite: (id: string, favorite: boolean) => call<void>("set_favorite", { id, favorite }),
  setCompleted: (id: string, completed: boolean) => call<void>("set_completed", { id, completed }),
  setOverrides: (id: string, overrides: T.GameOverrides) => call<T.Game>("set_game_overrides", { id, overrides }),
  setHackOptions: (id: string, isHack: boolean | null, hackTitle: string | null, hackTransfers: boolean) =>
    call<T.Game>("set_hack_options", { id, isHack, hackTitle, hackTransfers }),
  setGameCore: (id: string, core: string | null) => call<void>("set_game_core", { id, core }),
  emulatorStatus: () => call<T.EmulatorStatus>("get_emulator_status"),
  launch: (id: string) => call<{ gameId: string; seconds: number }>("launch_game", { id }),
  runningGame: () => call<{ gameId: string; seconds: number } | null>("get_running_game"),
  recentSessions: (limit?: number) => call<T.PlaySession[]>("recent_sessions", { limit }),

  // Saves & backups
  backups: (gameId?: string | null) => call<T.BackupRecord[]>("list_backups", { gameId: gameId ?? null }),
  createBackup: (gameId: string) => call<T.BackupRecord>("create_backup", { gameId }),
  restoreBackup: (id: string) => call<T.BackupRecord | null>("restore_backup", { id }),
  deleteBackup: (id: string) => call<void>("delete_backup", { id }),
  importSave: (gameId: string, path: string) => call<T.SaveFileInfo>("import_save_file", { gameId, path }),

  // Pokémon
  collection: () => call<T.Collection>("get_collection"),
  saveContents: (gameId: string) => call<T.SaveContents>("get_save_contents", { gameId }),

  // Vault
  vaultBoxes: () => call<T.VaultBox[]>("list_vault_boxes"),
  vaultPokemon: (boxId?: number | null) => call<T.VaultPokemon[]>("list_vault_pokemon", { boxId: boxId ?? null }),
  createBox: (name: string) => call<T.VaultBox>("create_vault_box", { name }),
  renameBox: (id: number, name: string) => call<void>("rename_vault_box", { id, name }),
  deleteBox: (id: number) => call<void>("delete_vault_box", { id }),
  moveVaultPokemon: (id: string, boxId: number, slot: number) => call<void>("move_vault_pokemon", { id, boxId, slot }),
  exportVaultPokemon: (id: string) => call<string>("export_vault_pokemon", { id }),
  importVaultPokemon: (files?: string[]) => call<T.ImportResult>("import_vault_pokemon", { files: files ?? null }),

  // Transfers
  previewTransfer: (request: T.TransferRequest) => call<T.TransferPreview>("preview_transfer", { request }),
  executeTransfer: (request: T.TransferRequest) => call<T.TransferOutcome>("execute_transfer", { request }),
  transfers: (limit?: number) => call<T.TransferRecord[]>("list_transfers", { limit }),

  // RetroAchievements
  raTest: () => call<T.RaProfile>("ra_test_connection"),
  gameAchievements: (gameId: string, refresh = false) =>
    call<T.RaGameProgress | null>("get_game_achievements", { gameId, refresh }),
  cachedAchievements: () => call<Record<string, T.RaGameProgress>>("get_cached_achievements"),
  setRaGameId: (gameId: string, raGameId: number | null) => call<void>("set_ra_game_id", { gameId, raGameId }),
};

/** `pcart://` artwork URLs (served & cached by the Rust backend). */
export const art = {
  sprite: (dex: number, shiny = false) => convertFileSrc(`sprite/${dex}${shiny ? "/shiny" : ""}`, "pcart"),
  official: (dex: number, shiny = false) => convertFileSrc(`art/${dex}${shiny ? "/shiny" : ""}`, "pcart"),
  game: (id: string) => convertFileSrc(`game/${id}`, "pcart"),
};

export function errorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "message" in e) return String((e as T.AppError).message);
  return "Something went wrong.";
}
