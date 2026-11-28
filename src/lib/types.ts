// TypeScript mirrors of the Rust DTOs (serde camelCase).

export type Platform =
  | "gameBoy"
  | "gameBoyColor"
  | "gameBoyAdvance"
  | "nintendoDs"
  | "nintendo3ds"
  | "nintendoSwitch"
  | "other";

export type SaveFamily =
  | "gen1"
  | "gen2GoldSilver"
  | "gen2Crystal"
  | "gen3RubySapphire"
  | "gen3Emerald"
  | "gen3FireRedLeafGreen"
  | "gen4DiamondPearl"
  | "gen4Platinum"
  | "gen4HeartGoldSoulSilver"
  | "gen5BlackWhite"
  | "gen5Black2White2"
  | "gen6XY"
  | "gen6OmegaRubyAlphaSapphire"
  | "gen7SunMoon"
  | "gen7UltraSunUltraMoon";

export type HackSaveFormat = "unknown" | "modified";

export interface HackEntry {
  key: string;
  title: string;
  baseKey: string;
  saveFormat: HackSaveFormat;
  note: string;
}

export interface HackSaveCheck {
  matchesBaseFormat: boolean;
  detail: string;
}

export interface Game {
  id: string;
  romPath: string;
  fileName: string;
  platform: Platform;
  size: number;
  catalogKey: string | null;
  title: string;
  year: number | null;
  releaseDate: string | null;
  generation: number | null;
  developer: string | null;
  region: string | null;
  versionLabel: string | null;
  description: string | null;
  headerCode: string | null;
  headerTitle: string | null;
  saveFamily: SaveFamily | null;
  accent: string | null;
  favorite: boolean;
  missing: boolean;
  identified: boolean;
  raGameId: number | null;
  md5: string | null;
  lastPlayed: string | null;
  playSeconds: number;
  launchCount: number;
  addedAt: string;
  hasOverrides: boolean;
  coreOverride: string | null;
  completed: boolean;
  hack: string | null;
  baseTitle: string | null;
  hackSaveFormat: HackSaveFormat | null;
  hackTransfers: boolean;
}

export interface GameOverrides {
  catalogKey?: string | null;
  title?: string | null;
  year?: number | null;
  generation?: number | null;
  developer?: string | null;
  region?: string | null;
  description?: string | null;
  raGameId?: number | null;
  isHack?: boolean | null;
  hackTitle?: string | null;
  hackTransfers?: boolean | null;
}

export interface CatalogEntry {
  key: string;
  title: string;
  releaseDate: string;
  generation: number;
  platform: Platform;
  developer: string;
  description: string;
  accent: string;
}

export interface ScanReport {
  total: number;
  added: string[];
  updated: string[];
  moved: string[];
  missing: string[];
  notices: string[];
}

export interface SaveFileInfo {
  path: string;
  fileName: string;
  size: number;
  modified: string | null;
}

export interface TrainerSummary {
  name: string;
  gender: string;
  tid: number;
  sid: number;
  playTimeMinutes: number;
}

export interface SaveSummary {
  layout: string;
  trainer: TrainerSummary;
  partyCount: number;
  boxCount: number;
  pokemonCount: number;
  dexOwned: number;
  dexSeen: number;
  dexTotal: number;
  warnings: string[];
  readOnly: string | null;
}

export interface RetroArchInstall {
  kind: "flatpak" | "steam" | "system" | "appBundle" | "custom";
  label: string;
  program: string;
  prefixArgs: string[];
  coresDir: string | null;
  selector: string;
}

export interface InstalledCore {
  id: string;
  name: string;
  path: string;
  platforms: Platform[];
}

export interface KnownCore {
  id: string;
  name: string;
  platforms: Platform[];
}

export interface LaunchCheck {
  ready: boolean;
  retroarch: RetroArchInstall | null;
  core: InstalledCore | null;
  installedCores: InstalledCore[];
  recommendedCores: KnownCore[];
  problems: string[];
  guidance: string[];
  romPath: string;
}

export interface PlaySession {
  id: number;
  gameId: string;
  startedAt: string;
  endedAt: string | null;
  seconds: number | null;
  exitCode: number | null;
  error: string | null;
}

export interface GameDetail {
  game: Game;
  save: SaveFileInfo | null;
  expectedSavePath: string;
  states: SaveFileInfo[];
  saveSummary: SaveSummary | null;
  saveError: string | null;
  saveSupport: "supported" | "unsupported";
  sessions: PlaySession[];
  launch: LaunchCheck;
  running: boolean;
  hackCheck: HackSaveCheck | null;
}

export interface EmulatorStatus {
  installs: RetroArchInstall[];
  active: RetroArchInstall | null;
  cores: InstalledCore[];
  knownCores: KnownCore[];
  runningGameId: string | null;
  guidance: string[];
}

export type Gender = "male" | "female" | "genderless";

export interface Stats {
  hp: number;
  atk: number;
  def: number;
  spa: number;
  spd: number;
  spe: number;
}

export interface MoveSlot {
  id: number;
  name: string;
  moveType: string;
  pp: number;
  ppUps: number;
}

export type NativeFormat = "pk1" | "pk2" | "pk3" | "pk4" | "pk5" | "pk6" | "pk7";

export interface Pokemon {
  format: NativeFormat;
  fingerprint: string;
  species: number;
  speciesName: string;
  types: string[];
  form: string | null;
  nickname: string;
  isNicknamed: boolean;
  isEgg: boolean;
  level: number;
  exp: number;
  pid: number;
  tid: number;
  sid: number;
  otName: string;
  otGender: Gender;
  gender: Gender;
  shiny: boolean;
  nature: string;
  ability: string;
  abilityId: number;
  abilitySlot: number;
  heldItem: { id: number; name: string } | null;
  moves: MoveSlot[];
  ivs: Stats;
  evs: Stats;
  contest: { cool: number; beauty: number; cute: number; smart: number; tough: number; sheen: number };
  stats: Stats | null;
  friendship: number;
  pokerus: number;
  metLocation: string;
  metLevel: number;
  ball: string;
  originGame: string;
  originGameId: number;
  originGeneration: number;
  language: string;
  markings: number;
  ribbons: string[];
  fatefulEncounter: boolean;
  checksumValid: boolean;
}

export type SlotRef = { kind: "party"; index: number } | { kind: "box"; boxIndex: number; slot: number };

export interface SaveMon {
  location: SlotRef;
  locationLabel: string;
  pokemon: Pokemon;
}

export interface SaveBox {
  index: number;
  name: string;
  slots: (SaveMon | null)[];
}

export interface ParsedSave {
  family: SaveFamily;
  layout: string;
  trainer: TrainerSummary;
  party: SaveMon[];
  boxes: SaveBox[];
  pokedexOwned: number[];
  pokedexSeen: number[];
  warnings: string[];
  readOnly: string | null;
}

export interface SaveContents {
  gameId: string;
  title: string;
  savePath: string;
  hasSaveStates: boolean;
  save: ParsedSave;
}

export interface OwnedLocation {
  kind: "save" | "vault";
  gameId: string | null;
  gameTitle: string | null;
  label: string;
  slot: SlotRef | null;
  vaultId: string | null;
  vaultBox: number | null;
}

export interface OwnedPokemon {
  key: string;
  pokemon: Pokemon;
  location: OwnedLocation;
  firstSeenAt: string | null;
}

export interface SaveStatus {
  gameId: string;
  title: string;
  status: "ok" | "missing" | "unsupported" | "error";
  message: string | null;
  trainer: TrainerSummary | null;
  count: number;
  dexOwned: number;
}

export interface CollectionStats {
  totalPokemon: number;
  uniqueSpecies: number;
  shinyPokemon: number;
  shinySpecies: number;
  eggs: number;
  inVault: number;
  inSaves: number;
  nationalDexSize: number;
  completionPercent: number;
  byGeneration: Record<string, { pokemon: number; species: number; speciesTotal: number }>;
  byGame: { label: string; gameId: string | null; count: number }[];
}

export interface Collection {
  pokemon: OwnedPokemon[];
  saves: SaveStatus[];
  stats: CollectionStats;
  collectedSpecies: number[];
  shinySpecies: number[];
  generatedAt: string;
}

export interface SpeciesInfo {
  dex: number;
  name: string;
  gen: number;
  types: string[];
  genderRate: number;
  growthRate: number;
  legendary: boolean;
  mythical: boolean;
}

export interface VaultBox {
  id: number;
  name: string;
  position: number;
  count: number;
  capacity: number;
}

export interface VaultPokemon {
  id: string;
  boxId: number;
  slot: number;
  pokemon: Pokemon;
  sourceGameId: string | null;
  sourceLabel: string | null;
  addedAt: string;
}

export interface ImportResult {
  imported: string[];
  skipped: string[];
}

export type Endpoint =
  | { kind: "save"; gameId: string; slot: SlotRef | null }
  | { kind: "vault"; pokemonId: string | null; boxId: number | null };

export interface TransferRequest {
  source: Endpoint;
  destination: Endpoint;
  fingerprint: string;
}

export interface Check {
  label: string;
  ok: boolean;
  blocking: boolean;
  detail: string;
}

export interface TransferPreview {
  allowed: boolean;
  pokemon: Pokemon;
  kind: string;
  sourceLabel: string;
  destLabel: string;
  checks: Check[];
  blockers: string[];
  warnings: string[];
}

export interface TransferOutcome {
  transferId: string;
  destLabel: string;
  vaultId: string | null;
}

export interface TransferRecord {
  id: string;
  createdAt: string;
  completedAt: string | null;
  status: "committed" | "rolled_back" | "failed";
  kind: string;
  fingerprint: string;
  species: number;
  nickname: string;
  sourceLabel: string;
  destLabel: string;
  sourceGameId: string | null;
  destGameId: string | null;
  error: string | null;
}

export interface BackupRecord {
  id: string;
  gameId: string | null;
  savePath: string;
  backupPath: string;
  sha256: string;
  size: number;
  reason: string;
  automatic: boolean;
  transferId: string | null;
  createdAt: string;
  exists: boolean;
}

export interface Settings {
  version: number;
  general: {
    theme: "light" | "dark" | "system";
    language: string;
    trainerName: string;
    autoDetectRoms: boolean;
    autoOrganize: boolean;
    autoMetadata: boolean;
    reduceMotion: boolean;
  };
  retroachievements: { username: string; apiKey: string };
  data: { automaticBackupsPerGame: number; backupBeforeLaunch: boolean };
  advanced: { experimental: boolean; verboseLogs: boolean };
}

export interface EmulatorConfig {
  version: number;
  retroarchPath: string | null;
  coresDir: string | null;
  coreByPlatform: Record<string, string>;
  centralizeSaves: boolean;
  fullscreen: boolean;
}

export interface Paths {
  root: string;
  games: string;
  saves: string;
  vault: string;
  vaultPokemon: string;
  vaultTransfers: string;
  data: string;
  db: string;
  metadata: string;
  backups: string;
  logs: string;
  artwork: string;
  artworkGames: string;
  artworkPokemon: string;
  artworkAvatars: string;
  settingsDir: string;
  settingsFile: string;
  emulatorConfigFile: string;
}

export interface AppInfo {
  version: string;
  os: string;
  paths: Paths;
  firstRun: boolean;
  notices: string[];
}

export interface FormatCapability {
  generation: number;
  games: string;
  platform: string;
  read: boolean;
  write: boolean;
  transfer: boolean;
  notes: string;
}

export interface Diagnostics {
  capabilities: FormatCapability[];
  storage: { label: string; path: string; bytes: number; files: number }[];
  logTail: string[];
  databaseVersion: number;
  retroarchRunning: boolean;
  counts: Record<string, number>;
}

export interface RaProfile {
  user: string;
  userPic: string | null;
  memberSince: string | null;
  totalPoints: number;
  richPresence: string | null;
}

export interface RaAchievement {
  id: number;
  title: string;
  description: string;
  points: number;
  badge: string;
  displayOrder: number;
  earnedAt: string | null;
  earnedHardcore: boolean;
}

export interface RaGameProgress {
  gameId: number;
  title: string;
  console: string;
  icon: string | null;
  total: number;
  earned: number;
  earnedHardcore: number;
  completion: number;
  pointsTotal: number;
  pointsEarned: number;
  url: string;
  achievements: RaAchievement[];
  fetchedAt: string;
  matchMethod: string | null;
}

export interface AppError {
  code: string;
  message: string;
}
