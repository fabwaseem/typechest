// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
import { Dialog as D } from "@base-ui/react/dialog";
import { Menu } from "@base-ui/react/menu";
import { Popover as P } from "@base-ui/react/popover";
import { Slider as S } from "@base-ui/react/slider";
import { Tooltip } from "@base-ui/react/tooltip";
import { IconCheck, IconChevronDown, IconChevronRight, IconX } from "@tabler/icons-react";
import {
  type ButtonHTMLAttributes,
  type CSSProperties,
  type PointerEvent,
  type ReactElement,
  type ReactNode,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { faceName, useFace } from "@/lib/fonts";
import { cx } from "@/lib/format";
import type { MenuItem } from "@/lib/store";

type ButtonProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  main?: boolean;
  plain?: boolean;
  danger?: boolean;
  busy?: boolean;
};
export function Button({ main, plain, danger, busy, className, children, disabled, ...rest }: ButtonProps) {
  return (
    <button
      type="button"
      className={cx("btn", className)}
      data-main={main || undefined}
      data-plain={plain || undefined}
      data-danger={danger || undefined}
      disabled={disabled || busy}
      aria-busy={busy || undefined}
      {...rest}
    >
      {children}
    </button>
  );
}

export function Tip({
  text,
  keys,
  children,
  side = "bottom",
}: {
  text: string;
  keys?: string;
  children: ReactElement;
  side?: "top" | "bottom" | "left" | "right";
}) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger render={children} />
      <Tooltip.Portal>
        <Tooltip.Positioner side={side} sideOffset={6} className="z-[90]">
          <Tooltip.Popup className="tip">
            {text}
            {keys && <span className="kbd">{keys}</span>}
          </Tooltip.Popup>
        </Tooltip.Positioner>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

type IconProps = Omit<ButtonHTMLAttributes<HTMLButtonElement>, "children"> & {
  label: string;
  keys?: string;
  pressed?: boolean;
  children: ReactNode;
  side?: "top" | "bottom" | "left" | "right";
};
export function IconButton({ label, keys, pressed, children, className, side, ...rest }: IconProps) {
  return (
    <Tip text={label} keys={keys} side={side}>
      <button
        type="button"
        className={cx("icon-btn", className)}
        aria-label={label}
        aria-pressed={pressed}
        {...rest}
      >
        {children}
      </button>
    </Tip>
  );
}

export function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: { value: T; label: string; icon?: ReactNode; tip?: string }[];
  onChange: (v: T) => void;
}) {
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset cannot be laid out as an inline group
    <div className="seg" role="group" aria-label={label}>
      {options.map((o) => {
        const b = (
          <button
            key={o.value}
            type="button"
            aria-pressed={value === o.value}
            aria-label={o.tip ?? o.label}
            onClick={() => onChange(o.value)}
          >
            {o.icon}
            {o.label}
          </button>
        );
        return o.tip ? (
          <Tip key={o.value} text={o.tip}>
            {b}
          </Tip>
        ) : (
          b
        );
      })}
    </div>
  );
}

/** The on and off switch for fonts: a piece of type that takes ink. */
export function Sort({
  state,
  label,
  onChange,
  busy,
  disabled,
  tabIndex,
}: {
  state: boolean | "mixed";
  label: string;
  onChange: (on: boolean) => void;
  busy?: boolean;
  disabled?: boolean;
  tabIndex?: number;
}) {
  return (
    <button
      type="button"
      role="switch"
      className="sort"
      aria-checked={state}
      aria-label={label}
      title={label}
      data-busy={busy || undefined}
      disabled={disabled}
      tabIndex={tabIndex}
      onClick={(e) => {
        e.stopPropagation();
        if (!busy) onChange(state !== true);
      }}
      onDoubleClick={(e) => e.stopPropagation()}
    />
  );
}

export function Slider({
  label,
  value,
  min,
  max,
  step = 1,
  onChange,
  className,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number) => void;
  className?: string;
}) {
  return (
    <S.Root
      value={value}
      min={min}
      max={max}
      step={step}
      onValueChange={(v) => onChange(Array.isArray(v) ? (v[0] ?? min) : (v as number))}
      className={cx("flex items-center", className)}
    >
      <S.Control className="slider-control">
        <S.Track className="slider-track">
          <S.Indicator className="slider-indicator" />
          <S.Thumb className="slider-thumb" aria-label={label} />
        </S.Track>
      </S.Control>
    </S.Root>
  );
}

/** A number that can be typed. Bad input falls back to what it was. */
export function NumberField({
  label,
  value,
  min,
  max,
  step = 1,
  onChange,
  width = 52,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number) => void;
  width?: number;
}) {
  const [draft, setDraft] = useState<string | null>(null);
  const shown = draft ?? String(Math.round(value * 100) / 100);
  const commit = () => {
    const v = Number(draft?.replace(",", "."));
    if (draft?.trim() && Number.isFinite(v)) onChange(Math.min(max, Math.max(min, v)));
    setDraft(null);
  };
  return (
    <input
      className="field text-center"
      style={{ width }}
      aria-label={label}
      inputMode="decimal"
      value={shown}
      onChange={(e) => setDraft(e.target.value)}
      onFocus={(e) => e.target.select()}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
        if (e.key === "Escape") setDraft(null);
        const way = e.key === "ArrowUp" ? 1 : e.key === "ArrowDown" ? -1 : 0;
        if (way) {
          e.preventDefault();
          setDraft(null);
          onChange(
            Math.min(
              max,
              Math.max(min, Math.round((value + way * step * (e.shiftKey ? 10 : 1)) * 100) / 100),
            ),
          );
        }
      }}
    />
  );
}

export function MenuItems({ items }: { items: MenuItem[] }) {
  return items.map((m, i) => {
    // biome-ignore lint/suspicious/noArrayIndexKey: menus are built once and never reordered
    if (m.line) return <div key={i} className="menu-line" />;
    if (m.items)
      return (
        <Menu.SubmenuRoot key={m.label}>
          <Menu.SubmenuTrigger className="menu-item" disabled={m.disabled}>
            <span className="w-3.5" />
            <span className="flex-1">{m.label}</span>
            <IconChevronRight size={14} />
          </Menu.SubmenuTrigger>
          <Menu.Portal>
            <Menu.Positioner sideOffset={2} alignOffset={-5} className="z-[80]">
              <Menu.Popup className="float menu">
                <MenuItems items={m.items} />
              </Menu.Popup>
            </Menu.Positioner>
          </Menu.Portal>
        </Menu.SubmenuRoot>
      );
    return (
      <Menu.Item
        key={m.label}
        className={cx("menu-item", m.danger && "text-red")}
        disabled={m.disabled}
        onClick={m.run}
      >
        <span className="grid w-3.5 place-items-center">{m.checked && <IconCheck size={14} />}</span>
        <span className="flex-1 pr-4">{m.label}</span>
        {m.shortcut && <span className="kbd">{m.shortcut}</span>}
      </Menu.Item>
    );
  });
}

export function MenuButton({
  label,
  items,
  children,
  className,
  align = "start",
}: {
  label: string;
  items: () => MenuItem[];
  children: ReactNode;
  className?: string;
  align?: "start" | "end";
}) {
  const [open, setOpen] = useState(false);
  return (
    <Menu.Root open={open} onOpenChange={setOpen}>
      <Menu.Trigger className={cx("btn", className)} aria-label={label} title={label}>
        {children}
      </Menu.Trigger>
      <Menu.Portal>
        <Menu.Positioner sideOffset={4} align={align} className="z-[80]">
          <Menu.Popup className="float menu">{open && <MenuItems items={items()} />}</Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}

export function Choice<T extends string>({
  label,
  value,
  options,
  onChange,
  className,
  icon,
}: {
  label: string;
  value: T;
  options: { value: T; label: string }[];
  onChange: (v: T) => void;
  className?: string;
  /** Shown in place of the current choice, which moves to the tooltip. */
  icon?: ReactNode;
}) {
  return (
    <MenuButton
      label={`${label}: ${options.find((o) => o.value === value)?.label ?? ""}`}
      className={className}
      items={() =>
        options.map((o) => ({ label: o.label, checked: o.value === value, run: () => onChange(o.value) }))
      }
    >
      {icon ?? <span className="truncate">{options.find((o) => o.value === value)?.label}</span>}
      <IconChevronDown size={13} className="text-faint" />
    </MenuButton>
  );
}

export function Pop({
  trigger,
  children,
  width,
  align = "start",
}: {
  trigger: ReactElement;
  children: (close: () => void) => ReactNode;
  width: number;
  align?: "start" | "end";
}) {
  const [open, setOpen] = useState(false);
  return (
    <P.Root open={open} onOpenChange={setOpen}>
      <P.Trigger render={trigger} />
      <P.Portal>
        <P.Positioner sideOffset={4} align={align} className="z-[70]" collisionPadding={8}>
          <P.Popup className="float flex max-h-[min(480px,75vh)] flex-col" style={{ width }}>
            {children(() => setOpen(false))}
          </P.Popup>
        </P.Positioner>
      </P.Portal>
    </P.Root>
  );
}

export function Modal({
  title,
  children,
  footer,
  width = 480,
  height,
  onClose,
}: {
  title: string;
  children: ReactNode;
  footer?: ReactNode;
  width?: number;
  height?: number;
  onClose: () => void;
}) {
  const popup = useRef<HTMLDivElement>(null);
  return (
    <D.Root open onOpenChange={(o) => !o && onClose()}>
      <D.Portal>
        <D.Backdrop className="backdrop z-[60]" />
        <D.Popup
          ref={popup}
          className="dialog z-[61]"
          style={{ width, height }}
          // The dialog itself, or the one field it is about. Never the Close button.
          initialFocus={() => popup.current?.querySelector<HTMLElement>("[data-first]") ?? popup.current}
        >
          <div className="flex h-11 shrink-0 items-center gap-2 border-rule border-b pr-2 pl-4">
            <D.Title className="min-w-0 flex-1 truncate text-15">{title}</D.Title>
            <D.Close className="icon-btn" aria-label="Close dialog">
              <IconX size={16} />
            </D.Close>
          </div>
          <div className="min-h-0 flex-1 overflow-y-auto">{children}</div>
          {footer && (
            <div className="flex shrink-0 items-center justify-end gap-2 border-rule border-t px-4 py-3">
              {footer}
            </div>
          )}
        </D.Popup>
      </D.Portal>
    </D.Root>
  );
}

/** A line set in one of the user's fonts. Letters the font lacks show as empty boxes. */
export function Sample({
  id,
  text,
  size,
  style,
  className,
  lines,
  fit,
  dir,
}: {
  id: number;
  text: string;
  size: number;
  style?: CSSProperties;
  className?: string;
  /** Wraps the text and keeps its line breaks. */
  lines?: boolean;
  /** Shrinks the line to fit its box, down to this many pixels. */
  fit?: number;
  dir?: "auto";
}) {
  const state = useFace(id);
  const box = useRef<HTMLSpanElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: anything that changes the drawn width measures again
  useLayoutEffect(() => {
    const el = box.current;
    if (!el || !fit) return;
    const measure = () => {
      el.style.fontSize = `${size}px`;
      if (el.scrollWidth > el.clientWidth)
        el.style.fontSize = `${Math.max(fit, Math.floor((size * el.clientWidth * 0.985) / el.scrollWidth))}px`;
    };
    measure();
    const o = new ResizeObserver(measure);
    if (el.parentElement) o.observe(el.parentElement);
    return () => o.disconnect();
  }, [state, text, size, fit, style?.fontVariationSettings, style?.fontFeatureSettings]);
  if (state === "failed")
    return (
      <span className={cx("text-12 text-[var(--paper-faint)]", className)}>
        This font cannot be shown. See Check-up for the reason.
      </span>
    );
  return (
    <span
      ref={box}
      dir={dir}
      className={cx("sample block", className)}
      style={{
        fontFamily: `"${faceName(id)}", "Missing"`,
        fontSize: size,
        lineHeight: 1.3,
        // Nothing is shown in a stand-in font while the real one loads.
        visibility: state === "ready" ? undefined : "hidden",
        ...(lines ? { whiteSpace: "pre-wrap", overflow: "visible", overflowWrap: "anywhere" } : null),
        ...style,
      }}
    >
      {text}
    </span>
  );
}

export function Grip({
  label,
  value,
  min,
  max,
  side,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  /** Which side of the grip the resized pane is on. */
  side: "left" | "right";
  onChange: (v: number) => void;
}) {
  const from = useRef<{ x: number; value: number } | null>(null);
  const way = side === "left" ? 1 : -1;
  const clamp = (v: number) => Math.round(Math.min(max, Math.max(min, v)));
  const move = (e: PointerEvent) => {
    if (from.current) onChange(clamp(from.current.value + (e.clientX - from.current.x) * way));
  };
  return (
    // biome-ignore lint/a11y/useSemanticElements: a movable separator has no native element
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={value}
      aria-valuemin={min}
      aria-valuemax={max}
      tabIndex={0}
      className="grip"
      onPointerDown={(e) => {
        from.current = { x: e.clientX, value };
        e.currentTarget.setPointerCapture(e.pointerId);
      }}
      onPointerMove={move}
      onPointerUp={() => {
        from.current = null;
      }}
      onKeyDown={(e) => {
        const d = e.key === "ArrowRight" ? 16 : e.key === "ArrowLeft" ? -16 : 0;
        if (d) {
          e.preventDefault();
          onChange(clamp(value + d * way));
        }
      }}
    />
  );
}

export function Row({ label, hint, children }: { label: string; hint?: string; children?: ReactNode }) {
  const id = useId();
  return (
    // biome-ignore lint/a11y/useSemanticElements: a settings row is a labelled group, not a form fieldset
    <div
      role="group"
      aria-labelledby={id}
      className="flex items-center gap-4 border-rule border-b py-3 last:border-0"
    >
      <div className="min-w-0 flex-1">
        <div id={id}>{label}</div>
        {hint && <div className="mt-0.5 text-12 text-soft">{hint}</div>}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}

export function Empty({
  title,
  text,
  children,
  icon,
}: {
  title: string;
  text: string;
  children?: ReactNode;
  icon?: ReactNode;
}) {
  return (
    <div className="grid h-full place-items-center overflow-auto p-6">
      <div className="max-w-[420px] text-center">
        {icon && <div className="mb-3 flex justify-center text-brass">{icon}</div>}
        <h2 className="text-15">{title}</h2>
        <p className="mt-1.5 text-soft">{text}</p>
        {children && <div className="mt-4 flex flex-wrap justify-center gap-2">{children}</div>}
      </div>
    </div>
  );
}

/** Shown only when a wait is long enough to notice. */
export function Waiting({ text }: { text: string }) {
  return (
    <div className="grid h-full place-items-center">
      <p className="animate-[wait_400ms_300ms_both] text-soft" role="status">
        {text}
      </p>
    </div>
  );
}

export function Failed({ error, retry }: { error: { message: string; hint?: string }; retry?: () => void }) {
  return (
    <Empty title={error.message} text={error.hint ?? "Try again, or restart Typechest."}>
      {retry && <Button onClick={retry}>Try again</Button>}
    </Empty>
  );
}
