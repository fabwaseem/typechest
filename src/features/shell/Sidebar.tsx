// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import {
  IconBriefcase2,
  IconClock,
  IconDeviceDesktop,
  IconFilter,
  IconFolder,
  IconFolderOff,
  IconLetterCase,
  IconPlus,
  IconSettings,
  IconStar,
  IconTag,
  IconTypography,
} from "@tabler/icons-react";
import type { ReactNode } from "react";
import { IconButton, Sort } from "@/components/ui";
import {
  addFolder,
  attempt,
  deleteCollection,
  deleteProject,
  deleteTag,
  newProject,
  refresh,
  say,
  scan,
  turnOff,
  turnOn,
} from "@/lib/actions";
import { useOverview } from "@/lib/data";
import { emptyFilter, fileName, filterCount, n, plural } from "@/lib/format";
import { type FolderInfo, ipc, type Project } from "@/lib/ipc";
import { type MenuItem, openMenu, set, show, useStore } from "@/lib/store";
import { keys, OS, SHOW_FILE } from "@/lib/system";

function Item({
  icon,
  label,
  count,
  scope,
  title,
  menu,
  extra,
  quiet,
}: {
  icon: ReactNode;
  label: string;
  count?: number;
  scope: string;
  title?: string;
  menu?: () => MenuItem[];
  extra?: ReactNode;
  quiet?: boolean;
}) {
  const current = useStore((s) => s.bench === "cabinet" && s.filter.scope === scope);
  return (
    <div className="relative">
      <button
        type="button"
        className="side-row"
        aria-current={current || undefined}
        title={title}
        onClick={() => set({ filter: emptyFilter(scope), bench: "cabinet", picked: [], cursor: null })}
        onContextMenu={(e) => {
          e.preventDefault();
          if (menu) openMenu(e.clientX, e.clientY, menu());
        }}
      >
        <span className={quiet ? "text-faint" : "text-soft"}>{icon}</span>
        <span className="min-w-0 flex-1 truncate">{label}</span>
        {count !== undefined && <span className="text-12 text-faint">{n(count)}</span>}
        {extra && <span className="w-[26px]" />}
      </button>
      {extra && <span className="absolute top-[5px] right-2 flex">{extra}</span>}
    </div>
  );
}

function Section({ title, action, children }: { title: string; action?: ReactNode; children: ReactNode }) {
  return (
    <section aria-label={title} className="mt-3">
      <div className="flex h-7 items-center pr-1 pl-2.5">
        <h2 className="flex-1 text-12 text-soft">{title}</h2>
        {action}
      </div>
      {children}
    </section>
  );
}
const Hint = ({ children }: { children: ReactNode }) => (
  <p className="px-2.5 pb-1 text-12 text-faint">{children}</p>
);

function rename(title: string, value: string, run: (v: string) => Promise<unknown>) {
  show({
    type: "name",
    title,
    label: "Name",
    value,
    action: "Rename",
    run: async (v) => {
      await run(v);
      await refresh();
    },
  });
}

const projectIds = async (p: Project) =>
  (await ipc.projectMembers(p.id)).flatMap((m) => (m.face ? [m.face] : []));

function ProjectRow({ p }: { p: Project }) {
  const flip = (on: boolean) =>
    void attempt(async () => {
      const ids = await projectIds(p);
      await (on ? turnOn(ids) : turnOff(ids));
    });
  return (
    <Item
      icon={<IconBriefcase2 size={16} stroke={1.6} />}
      label={p.name}
      count={p.count}
      scope={`project:${p.id}`}
      title={p.missing ? `${p.name}: ${plural(p.missing, "font")} no longer in the library` : p.name}
      extra={
        p.count > 0 && (
          <Sort
            state={p.active === 0 ? false : p.active === p.count ? true : "mixed"}
            label={`${p.name}: ${p.active} of ${p.count} on`}
            onChange={flip}
          />
        )
      }
      menu={() => [
        { label: "Turn on all", disabled: p.active === p.count, run: () => flip(true) },
        { label: "Turn off all", disabled: !p.active, run: () => flip(false) },
        { line: true },
        {
          label: "Make a specimen…",
          disabled: !p.count,
          run: () => void attempt(async () => show({ type: "specimen", ids: await projectIds(p) })),
        },
        { label: "Rename…", run: () => rename("Rename project", p.name, (v) => ipc.saveProject(p.id, v)) },
        { label: "Delete project", danger: true, run: () => void deleteProject(p.id) },
      ]}
    />
  );
}

function FolderRow({ f }: { f: FolderInfo }) {
  const name = f.origin === "sample" ? "Sample fonts" : fileName(f.path) || f.path;
  return (
    <Item
      icon={f.online ? <IconFolder size={16} stroke={1.6} /> : <IconFolderOff size={16} stroke={1.6} />}
      quiet={!f.online}
      label={name}
      count={f.count}
      scope={`folder:${f.id}`}
      title={f.online ? f.path : `${f.path} cannot be reached. Connect the drive, then scan it.`}
      menu={() => [
        { label: "Scan now", run: () => void scan(f.id) },
        { label: SHOW_FILE, disabled: !f.online, run: () => void attempt(() => ipc.reveal(f.path)) },
        { line: true },
        {
          label: "Remove from library…",
          danger: true,
          run: () =>
            show({
              type: "confirm",
              title: `Remove ${name} from the library?`,
              text: `${plural(f.count, "font")} will leave the library and any that are on will be turned off. The files stay where they are, and your tags, stars and projects are kept for when you add the folder again.`,
              action: "Remove folder",
              run: async () => {
                await ipc.removeFolder(f.id);
                set({ filter: emptyFilter(), cursor: null, inspect: null, picked: [] });
                await refresh();
                say(`Removed ${name}.`);
              },
            }),
        },
      ]}
    />
  );
}

export function Sidebar() {
  const { data: o } = useOverview();
  const width = useStore((s) => s.sidebar);
  const filter = useStore((s) => s.filter);
  if (!o) return <aside style={{ width, maxWidth: "20vw" }} className="shrink-0 bg-carcass" />;
  const folders = o.folders.filter((f) => f.origin !== "windows");
  return (
    <aside
      aria-label="Library"
      style={{ width, maxWidth: "20vw" }}
      className="flex shrink-0 flex-col bg-carcass"
    >
      <div className="min-h-0 flex-1 overflow-y-auto px-1.5 pt-1.5 pb-3">
        <Item icon={<IconLetterCase size={16} stroke={1.6} />} label="All fonts" count={o.all} scope="all" />
        <Item
          icon={<IconTypography size={16} stroke={1.6} />}
          label="Turned on"
          count={o.active}
          scope="active"
        />
        <Item icon={<IconStar size={16} stroke={1.6} />} label="Starred" count={o.starred} scope="starred" />
        <Item
          icon={<IconClock size={16} stroke={1.6} />}
          label="Added this month"
          count={o.recent}
          scope="recent"
        />
        <Item
          icon={<IconDeviceDesktop size={16} stroke={1.6} />}
          label={`${OS} fonts`}
          count={o.windows}
          scope="windows"
          title="Fonts already installed on this PC. Typechest only reads them."
          menu={() => [{ label: "Scan now", run: () => void scan(null) }]}
        />
        <Section
          title="Projects"
          action={
            <IconButton label="New project" className="h-6! w-6!" onClick={() => newProject()}>
              <IconPlus size={15} />
            </IconButton>
          }
        >
          {o.projects.map((p) => (
            <ProjectRow key={p.id} p={p} />
          ))}
          {!o.projects.length && <Hint>Group the fonts of one job, then turn them on together.</Hint>}
        </Section>
        <Section
          title="Smart collections"
          action={
            <IconButton
              label={
                filterCount(filter)
                  ? "Save these filters as a collection"
                  : "Set some filters first, then save them here"
              }
              className="h-6! w-6!"
              disabled={!filterCount(filter)}
              onClick={() => saveCollection()}
            >
              <IconPlus size={15} />
            </IconButton>
          }
        >
          {o.collections.map((c) => (
            <CollectionRow key={c.id} {...c} />
          ))}
          {!o.collections.length && (
            <Hint>Save a set of filters. New fonts that match join by themselves.</Hint>
          )}
        </Section>
        {o.tags.length > 0 && (
          <Section title="Tags">
            {o.tags.map(([t, count]) => (
              <Item
                key={t}
                icon={<IconTag size={16} stroke={1.6} />}
                label={t}
                count={count}
                scope={`tag:${t}`}
                menu={() => [
                  { label: "Rename…", run: () => rename("Rename tag", t, (v) => ipc.renameTag(t, v)) },
                  { label: "Delete tag", danger: true, run: () => void deleteTag(t) },
                ]}
              />
            ))}
          </Section>
        )}
        <Section
          title="Folders"
          action={
            <IconButton
              label="Add a font folder"
              keys={keys("Ctrl+O")}
              className="h-6! w-6!"
              onClick={() => void addFolder()}
            >
              <IconPlus size={15} />
            </IconButton>
          }
        >
          {folders.map((f) => (
            <FolderRow key={f.id} f={f} />
          ))}
          {!folders.length && <Hint>Add a folder, or drop one on this window.</Hint>}
        </Section>
      </div>
      <div className="border-rule border-t px-1.5 py-1">
        <button type="button" className="side-row" onClick={() => show({ type: "settings" })}>
          <IconSettings size={16} stroke={1.6} className="text-soft" />
          Settings
        </button>
      </div>
    </aside>
  );
}

export function saveCollection() {
  const { filter } = useStore.getState();
  show({
    type: "name",
    title: "Save as smart collection",
    label: "Collection name",
    value: "",
    action: "Save collection",
    run: async (name) => {
      await ipc.saveCollection(null, name, filter);
      await refresh();
      say(`Saved ${name}. It updates as fonts come and go.`);
    },
  });
}

function CollectionRow({
  id,
  name,
  filter,
  count,
}: {
  id: number;
  name: string;
  filter: Parameters<typeof deleteCollection>[2];
  count: number;
}) {
  const current = useStore(
    (s) =>
      s.bench === "cabinet" && JSON.stringify(s.filter) === JSON.stringify({ ...emptyFilter(), ...filter }),
  );
  return (
    <button
      type="button"
      className="side-row"
      aria-current={current || undefined}
      onClick={() =>
        set({ filter: { ...emptyFilter(), ...filter }, bench: "cabinet", picked: [], cursor: null })
      }
      onContextMenu={(e) => {
        e.preventDefault();
        openMenu(e.clientX, e.clientY, [
          {
            label: "Rename…",
            run: () => rename("Rename collection", name, (v) => ipc.saveCollection(id, v, filter)),
          },
          { label: "Delete collection", danger: true, run: () => void deleteCollection(id, name, filter) },
        ]);
      }}
    >
      <IconFilter size={16} stroke={1.6} className="text-soft" />
      <span className="min-w-0 flex-1 truncate">{name}</span>
      <span className="text-12 text-faint">{n(count)}</span>
    </button>
  );
}
