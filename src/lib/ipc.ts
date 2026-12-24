// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
// Every call to Rust, with its types. Names match the commands in src-tauri/src/commands.
import { Channel, invoke } from "@tauri-apps/api/core";

export interface AppError {
  kind: string;
  message: string;
  hint?: string;
  detail?: string;
}
export const asError = (e: unknown): AppError =>
  e && typeof e === "object" && "message" in e
    ? (e as AppError)
    : { kind: "internal", message: String(e || "Something went wrong.") };

export type ClassName = "sans" | "serif" | "slab" | "mono" | "script" | "display" | "symbol" | "unsorted";
export type Origin = "folder" | "sample" | "windows";
export type Format = "ttf" | "otf" | "ttc" | "woff" | "woff2";
export type LicenceKind = "ofl" | "apache" | "free" | "commercial" | "unknown";

export interface Axis {
  tag: string;
  name: string;
  min: number;
  default: number;
  max: number;
}
export interface Problem {
  severity: "flawed" | "damaged";
  text: string;
}
export interface Face {
  id: number;
  family: string;
  familyKey: string;
  style: string;
  fullName: string;
  psName: string;
  weight: number;
  width: number;
  italic: boolean;
  class: ClassName;
  foundry: string;
  licence: LicenceKind;
  embedding: "installable" | "editable" | "preview" | "restricted";
  axes: Axis[];
  features: string;
  sample: string | null;
  glyphs: number;
  version: string;
  format: Format;
  origin: Origin;
  path: string;
  stamp: string;
  active: boolean;
  problems: Problem[];
}
export interface Family {
  key: string;
  name: string;
  class: ClassName;
  foundry: string;
  faces: number[];
  lead: number;
  leadSample: string | null;
  active: number;
  windows: number;
  damaged: number;
  variable: boolean;
  starred: boolean;
  tags: string[];
  added: number;
}
export interface Filter {
  scope: string;
  text: string;
  classes: ClassName[];
  weights: number[];
  widths: string[];
  styles: string[];
  langs: number[];
  features: string[];
  foundries: string[];
  licences: LicenceKind[];
  tags: string[];
  formats: Format[];
}
export type Counts = Record<string, number>;
export interface Facets {
  classes: Counts;
  weights: Counts;
  widths: Counts;
  styles: Counts;
  langs: Counts;
  features: Counts;
  foundries: Counts;
  licences: Counts;
  formats: Counts;
}
export interface FolderInfo {
  id: number;
  path: string;
  origin: Origin;
  count: number;
  online: boolean;
}
export interface Project {
  id: number;
  name: string;
  count: number;
  active: number;
  missing: number;
}
export interface Collection {
  id: number;
  name: string;
  filter: Filter;
  count: number;
}
export interface Overview {
  all: number;
  active: number;
  windows: number;
  starred: number;
  recent: number;
  folders: FolderInfo[];
  projects: Project[];
  collections: Collection[];
  tags: [string, number][];
}
export interface Progress {
  folder: string;
  total: number;
  done: number;
  fonts: number;
  current: string;
}
export interface Summary {
  files: number;
  read: number;
  fonts: number;
  removed: number;
  damaged: number;
  skipped: number;
  stopped: boolean;
  millis: number;
}
export interface Trouble {
  id: number;
  label: string;
  reason: string;
}
export interface Switched {
  changed: number[];
  clashes: Trouble[];
  refused: Trouble[];
}
export interface Sheet {
  meta: Omit<Face, "id" | "active" | "stamp" | "path" | "origin" | "format" | "familyKey"> & {
    designer: string;
    langs: string;
  };
  copyright: string;
  trademark: string;
  description: string;
  vendorUrl: string;
  designerUrl: string;
  licenceText: string;
  licenceUrl: string;
  vendor: string;
  instances: { name: string; coords: number[] }[];
  upem: number;
  ascender: number;
  descender: number;
  lineGap: number;
  typo: [number, number, number] | null;
  win: [number, number] | null;
  xHeight: number | null;
  capHeight: number | null;
  italicAngle: number;
  underline: [number, number] | null;
  averageWidth: number | null;
  outlines: string;
  characters: number;
  tables: [string, number][];
}
export interface Glyph {
  id: number;
  name: string;
  chars: number[];
  advance: number;
  path: string;
}
export interface FontCopy {
  file: number;
  face: number | null;
  path: string;
  origin: Origin;
  version: string;
  active: boolean;
  glyphs: number;
  added: number;
}
export interface CopyGroup {
  label: string;
  copies: FontCopy[];
}
export interface Sick {
  file: number;
  face: number | null;
  label: string;
  path: string;
  origin: Origin;
  problems: Problem[];
  fixable: boolean;
}
export interface Checkup {
  damaged: Sick[];
  flawed: Sick[];
  duplicates: CopyGroup[];
  clashes: CopyGroup[];
  checked: number;
}
export type Use = "pdf" | "office" | "web" | "app" | "send";
export interface Ruling {
  use: Use;
  verdict: "yes" | "check" | "no";
  why: string;
}
export interface Alike {
  /** How much of the letters falls in the same place, in percent. */
  shape: number | null;
  longer: number | null;
  sameWidths: boolean;
  size: number | null;
  lacks: string;
  wght: number | null;
}
export interface Candidate {
  ident: string;
  label: string;
  family: string;
  face: number | null;
  alike: Alike;
  why: string;
}
export interface JobRow {
  id: number;
  name: string;
  client: string;
  files: number;
  fonts: number;
  missing: number;
  ready: boolean;
  sample: boolean;
}
export interface JobFile {
  path: string;
  name: string;
  kind: string;
  problem: string | null;
  state: "same" | "changed" | "gone";
  canCopy: boolean;
}
export interface Ask {
  key: string;
  name: string;
  files: number[];
  status: "windows" | "on" | "library" | "swapped" | "missing";
  faces: number[];
  family: string | null;
  label: string | null;
  near: string[];
  embedded: boolean;
  words: string;
  letters: number;
  shapes: number;
  /** False when the search was stopped before this font. */
  compared: boolean;
  versions: [string, string] | null;
  check: Candidate | null;
  swap: Candidate | null;
  offer: Candidate | null;
  rulings: Ruling[];
}
export interface Handover {
  at: number;
  folder: string;
  sent: number;
  kept: number;
}
export interface JobView {
  id: number;
  name: string;
  client: string;
  sample: boolean;
  ready: boolean;
  files: JobFile[];
  asks: Ask[];
  uses: Use[];
  handovers: Handover[];
}
export interface Letter {
  c: string;
  n: number;
  adv: number;
  path: string;
}
export interface JobDetail {
  source: string | null;
  letters: Letter[];
  words: string;
  offers: Candidate[];
}
export interface Owned {
  seller: string;
  order: string;
  seats: number | null;
  covers: Use[];
  until: string;
  proof: string;
  note: string;
}
/** Kept whole for undo. What is inside is the backend's business. */
export type StoredJob = { id: number; name: string; data: unknown };
export interface Member {
  ident: string;
  label: string;
  face?: number | null;
}
export interface FacePick {
  id: number;
  axes?: [string, number][];
  features?: [string, number][];
}
export interface PairingText {
  heading: string;
  deck: string;
  body: string;
  headingSize: number;
  bodySize: number;
  headingLeading: number;
  bodyLeading: number;
}
export type Template = "family" | "waterfall" | "glyphs" | "pairing";
export interface SpecimenRequest {
  template: Template;
  faces: FacePick[];
  text: string;
  paper: "a4" | "letter";
  ink: string;
  ground: string;
  pairing?: PairingText;
}
export interface PairCss {
  headingFamily: string;
  headingWeight: number;
  headingItalic: boolean;
  headingSize: number;
  headingLeading: number;
  bodyFamily: string;
  bodyWeight: number;
  bodyItalic: boolean;
  bodySize: number;
  bodyLeading: number;
}
export interface About {
  version: string;
  dataFolder: string;
  activeFolder: string;
}
export interface DeletedProject {
  id: number;
  name: string;
  members: Member[];
}

export const ipc = {
  overview: () => invoke<Overview>("overview"),
  find: (filter: Filter, sort: string) =>
    invoke<{ families: Family[]; faces: number }>("find", { filter, sort }),
  facets: (scope: string) => invoke<Facets>("facets", { scope }),
  family: (key: string) => invoke<Face[]>("family", { key }),
  rows: (ids: number[]) => invoke<Face[]>("rows", { ids }),
  languages: () => invoke<string[]>("languages"),
  addFolder: (path: string) => invoke<number>("add_folder", { path }),
  addSample: () => invoke<number>("add_sample"),
  removeFolder: (id: number) => invoke<void>("remove_folder", { id }),
  scan: (folder: number | null, onProgress: (p: Progress) => void) => {
    const progress = new Channel<Progress>();
    progress.onmessage = onProgress;
    return invoke<Summary>("scan", { folder, progress });
  },
  stopScan: () => invoke<void>("stop_scan"),
  sheet: (id: number) => invoke<Sheet>("sheet", { id }),
  glyphs: (id: number, axes: [string, number][], start: number, count: number, find: string) =>
    invoke<{ total: number; glyphs: Glyph[] }>("glyphs", { id, axes, start, count, find }),
  activate: (ids: number[], force = false) => invoke<Switched>("activate", { ids, force }),
  deactivate: (ids: number[]) => invoke<Switched>("deactivate", { ids }),
  deactivateAll: () => invoke<number>("deactivate_all"),
  checkup: () => invoke<Checkup>("checkup"),
  setAside: (files: number[]) => invoke<{ ids: number[]; failed: string[] } | null>("set_aside", { files }),
  moveBack: (ids: number[]) => invoke<string[]>("move_back", { ids }),
  saveRepaired: (id: number) => invoke<string | null>("save_repaired", { id }),
  started: () => invoke<{ ended: string[]; repaired: number }>("started"),

  jobs: () => invoke<JobRow[]>("jobs"),
  newJob: (name: string) => invoke<number>("new_job", { name }),
  sampleJob: () => invoke<number>("sample_job"),
  job: (id: number) => invoke<JobView>("job", { id }),
  jobDetail: (id: number, key: string) => invoke<JobDetail>("job_detail", { id, key }),
  jobFiles: (id: number, paths: string[]) => invoke<number>("job_files", { id, paths }),
  jobHalt: () => invoke<void>("job_halt"),
  jobDropFiles: (id: number, paths: string[]) => invoke<void>("job_drop_files", { id, paths }),
  jobMatch: (id: number, key: string | null) => invoke<void>("job_match", { id, key }),
  jobSwap: (id: number, key: string, face: number | null, was: Candidate | null = null) =>
    invoke<Candidate | null>("job_swap", { id, key, face, was }),
  jobFill: (id: number) => invoke<string[]>("job_fill", { id }),
  jobReady: (id: number) => invoke<Switched>("job_ready", { id }),
  jobAway: (id: number) => invoke<Switched>("job_away", { id }),
  jobEdit: (id: number, name: string, client: string, uses: Use[]) =>
    invoke<void>("job_edit", { id, name, client, uses }),
  deleteJob: (id: number) => invoke<StoredJob>("delete_job", { id }),
  restoreJob: (job: StoredJob) => invoke<void>("restore_job", { job }),
  jobHandover: (id: number, copies: boolean) => invoke<Handover | null>("job_handover", { id, copies }),
  openHandover: (id: number) => invoke<void>("open_handover", { id }),
  ownedLicence: (family: string) => invoke<Owned | null>("owned_licence", { family }),
  setLicence: (family: string, licence: Owned | null) =>
    invoke<Owned | null>("set_licence", { family, licence }),
  pickProof: () => invoke<string | null>("pick_proof"),

  star: (families: string[], on: boolean) => invoke<void>("star", { families, on }),
  tag: (families: string[], tag: string, on: boolean) => invoke<void>("tag", { families, tag, on }),
  renameTag: (from: string, to: string | null) => invoke<string[]>("rename_tag", { from, to }),
  setClass: (family: string, cls: ClassName | null) => invoke<void>("set_class", { family, class: cls }),
  saveCollection: (id: number | null, name: string, filter: Filter) =>
    invoke<number>("save_collection", { id, name, filter }),
  deleteCollection: (id: number) => invoke<void>("delete_collection", { id }),
  saveProject: (id: number | null, name: string) => invoke<number>("save_project", { id, name }),
  deleteProject: (id: number) => invoke<DeletedProject>("delete_project", { id }),
  restoreProject: (project: DeletedProject) => invoke<void>("restore_project", { project }),
  projectAdd: (project: number, ids: number[], members: Member[] = []) =>
    invoke<Member[]>("project_add", { project, ids, members }),
  projectRemove: (project: number, idents: string[]) =>
    invoke<Member[]>("project_remove", { project, idents }),
  projectMembers: (project: number) =>
    invoke<(Member & { present: boolean })[]>("project_members", { project }),
  pairings: () => invoke<{ id: number; name: string; data: unknown }[]>("pairings"),
  savePairing: (id: number | null, name: string, data: unknown) =>
    invoke<number>("save_pairing", { id, name, data }),
  deletePairing: (id: number) => invoke<void>("delete_pairing", { id }),

  /** The page count, and one page as a picture. */
  specimenPreview: async (request: SpecimenRequest, page: number, dpi: number) => {
    const raw = await invoke<ArrayBuffer>("specimen_preview", { request, page, dpi });
    return {
      pages: new DataView(raw).getUint32(0, true),
      picture: new Blob([raw.slice(4)], { type: "image/png" }),
    };
  },
  specimenSave: (request: SpecimenRequest, name: string, png: boolean) =>
    invoke<string | null>("specimen_save", { request, name, png }),
  css: (ids: number[], pair: PairCss | null) =>
    invoke<{ css: string; check: string[] }>("css", { ids, pair }),
  cssSave: (ids: number[], pair: PairCss | null) => invoke<string | null>("css_save", { ids, pair }),

  settings: () => invoke<Record<string, string>>("settings"),
  setSetting: (key: string, value: string | null) => invoke<void>("set_setting", { key, value }),
  openNotices: (which: "licence" | "others") => invoke<void>("open_notices", { which }),
  about: () => invoke<About>("about"),
  exportData: () => invoke<string | null>("export_data"),
  importData: () => invoke<number | null>("import_data"),
  pickFolder: () => invoke<string | null>("pick_folder"),
  pickDocuments: () => invoke<string[]>("pick_documents"),
  reveal: (path: string) => invoke<void>("reveal", { path }),
  openFile: (path: string) => invoke<void>("open_file", { path }),
  openLink: (url: string) => invoke<void>("open_link", { url }),
  windowTheme: (theme: string) => invoke<void>("window_theme", { theme }),
};
