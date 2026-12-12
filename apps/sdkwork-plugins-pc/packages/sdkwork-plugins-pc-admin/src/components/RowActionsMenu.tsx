import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
} from 'react';

/**
 * One command inside a table row's overflow menu.
 *
 * The capability catalogs keep only the two commands an operator runs on
 * almost every row as permanent buttons — edit, and the lifecycle
 * enable/disable toggle — and move everything else (curated placement,
 * archive/restore, delete) behind one trigger. A row that rendered five to
 * seven outlined buttons wrapped the action cell into two or three lines and
 * pushed the name and status columns off-screen; one trigger keeps the column
 * narrow and every command discoverable in a stable order.
 */
export interface RowActionsMenuItem {
  /** Stable identity, used as the React key and for the row test hook. */
  key: string;
  /** Localized command label. */
  label: string;
  /** `danger` paints a destructive command (delete, revoke) in the alert tone. */
  tone?: 'default' | 'danger';
  /** Disabled while the row's own command is in flight. */
  disabled?: boolean;
  /** Runs the command; the menu closes before it is invoked. */
  onSelect: () => void;
}

export interface RowActionsMenuProps {
  /** Localized trigger label, e.g. “More”. */
  label: string;
  /** Commands that would otherwise render as extra buttons in the action cell. */
  items: readonly RowActionsMenuItem[];
  /**
   * Host-owned placement actions rendered above `items`.
   *
   * Curated placement (featured shelf, collection membership) belongs to the
   * composing console rather than to this catalog package, so the host passes
   * the actions it already renders and the menu keeps them together with the
   * package-owned commands instead of adding a second trigger to the row.
   */
  children?: ReactNode;
  /** Trigger class; defaults to the host console's secondary button. */
  triggerClassName?: string;
  /**
   * Custom trigger content for catalogs whose own button component owns the
   * look (their standalone app has no host `.admin-button` rules).
   */
  trigger?: (state: { open: boolean; toggle: () => void }) => ReactNode;
  /** Disables the trigger while a row command is running. */
  disabled?: boolean;
  /** Value rendered as `data-admin-row-menu`, for tests and e2e hooks. */
  testId?: string;
}

const PANEL_CLASS =
  'fixed z-40 flex max-h-80 min-w-48 max-w-64 flex-col gap-0.5 overflow-y-auto rounded-lg border border-slate-200 bg-white p-1 shadow-xl dark:border-zinc-800 dark:bg-zinc-900';

const ITEM_CLASS =
  'flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-sm text-slate-700 transition-colors hover:bg-slate-100 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-slate-400 disabled:cursor-not-allowed disabled:opacity-50 dark:text-zinc-200 dark:hover:bg-zinc-800';

const DANGER_ITEM_CLASS =
  'flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-sm text-rose-600 transition-colors hover:bg-rose-50 focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-rose-400 disabled:cursor-not-allowed disabled:opacity-50 dark:text-rose-400 dark:hover:bg-rose-950/40';

const DEFAULT_TRIGGER_CLASS = 'admin-button admin-button--secondary';

/**
 * Overflow menu for one catalog row.
 *
 * This file is mirrored verbatim by the three sibling capability consoles
 * (`sdkwork-mcp`, `sdkwork-plugins`, `sdkwork-agents`) and by the Cloud Router
 * plugin admin package. They are separate repositories, so the pattern cannot
 * be imported across them; keeping the module byte-identical is what makes the
 * four catalogs open the same panel with the same measurements, keyboard
 * behaviour and class contract. Change it in the same shape everywhere.
 *
 * Rendered inline (no portal) because every composing host already renders its
 * drawers and confirm dialogs that way through `position: fixed`, and no admin
 * surface wraps a list in a transformed container that would turn this panel
 * into a child of the row. Opening it measures the trigger, so the panel flips
 * above a row that sits near the bottom of the viewport instead of being cut
 * off, and any scroll or viewport resize closes it rather than leaving a
 * detached panel behind.
 */
export function RowActionsMenu({
  label,
  items,
  children,
  triggerClassName,
  trigger,
  disabled = false,
  testId,
}: RowActionsMenuProps) {
  const anchorRef = useRef<HTMLSpanElement | null>(null);
  const panelRef = useRef<HTMLDivElement | null>(null);
  const [open, setOpen] = useState(false);
  const [position, setPosition] = useState<{ top: number; left: number } | null>(null);

  const close = useCallback(() => {
    setOpen(false);
    setPosition(null);
  }, []);

  const toggle = useCallback(() => {
    setOpen((previous) => !previous);
  }, []);

  // A closed panel keeps no placement, so the next open re-measures instead of
  // flashing the previous row's coordinates.
  useEffect(() => {
    if (!open) setPosition(null);
  }, [open]);

  const focusTrigger = useCallback(() => {
    anchorRef.current?.querySelector<HTMLElement>('button')?.focus();
  }, []);

  // Measure after mount and before paint so the panel never appears at the
  // top-left corner of the viewport for one frame.
  useLayoutEffect(() => {
    if (!open) return;
    const anchorElement = anchorRef.current;
    const panelElement = panelRef.current;
    if (!anchorElement || !panelElement) return;
    const anchorRect = anchorElement.getBoundingClientRect();
    const panelRect = panelElement.getBoundingClientRect();
    const margin = 8;
    const gap = 4;
    const maxLeft = Math.max(margin, window.innerWidth - panelRect.width - margin);
    const left = Math.min(Math.max(margin, anchorRect.right - panelRect.width), maxLeft);
    const below = anchorRect.bottom + gap;
    const above = anchorRect.top - panelRect.height - gap;
    const fitsBelow = below + panelRect.height <= window.innerHeight - margin;
    setPosition({ top: fitsBelow || above < margin ? below : above, left });
  }, [open]);

  // Focus the first command once the panel is placed, so keyboard operators land
  // inside the menu instead of having to tab back into it.
  useEffect(() => {
    if (!open || position === null) return;
    panelRef.current?.querySelector<HTMLElement>('button:not(:disabled)')?.focus();
  }, [open, position]);

  useEffect(() => {
    if (!open) return;
    const handlePointerDown = (event: PointerEvent) => {
      const target = event.target;
      if (!(target instanceof Node)) return;
      if (panelRef.current?.contains(target) === true) return;
      if (anchorRef.current?.contains(target) === true) return;
      close();
    };
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented) return;
      event.preventDefault();
      close();
      focusTrigger();
    };
    const handleViewportChange = () => close();
    document.addEventListener('pointerdown', handlePointerDown, true);
    document.addEventListener('keydown', handleKeyDown);
    window.addEventListener('resize', handleViewportChange);
    window.addEventListener('scroll', handleViewportChange, true);
    return () => {
      document.removeEventListener('pointerdown', handlePointerDown, true);
      document.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('resize', handleViewportChange);
      window.removeEventListener('scroll', handleViewportChange, true);
    };
  }, [open, close, focusTrigger]);

  const handlePanelKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp' && event.key !== 'Home' && event.key !== 'End') {
      return;
    }
    const commands = Array.from(
      panelRef.current?.querySelectorAll<HTMLElement>('button:not(:disabled)') ?? [],
    );
    if (commands.length === 0) return;
    event.preventDefault();
    if (event.key === 'Home') {
      commands[0]?.focus();
      return;
    }
    if (event.key === 'End') {
      commands[commands.length - 1]?.focus();
      return;
    }
    const currentIndex = commands.indexOf(document.activeElement as HTMLElement);
    const step = event.key === 'ArrowDown' ? 1 : -1;
    const nextIndex = (currentIndex + step + commands.length) % commands.length;
    commands[nextIndex]?.focus();
  };

  const hasCommands = items.length > 0;
  const hasHostActions = children !== undefined && children !== null;
  if (!hasCommands && !hasHostActions) return null;

  return (
    <span className="relative inline-flex" ref={anchorRef}>
      {trigger ? (
        trigger({ open, toggle })
      ) : (
        <button
          aria-expanded={open}
          aria-haspopup="menu"
          className={triggerClassName ?? DEFAULT_TRIGGER_CLASS}
          data-admin-row-menu={testId}
          disabled={disabled}
          onClick={toggle}
          type="button"
        >
          {label}
        </button>
      )}
      {open ? (
        <div
          aria-label={label}
          className={PANEL_CLASS}
          data-admin-row-menu-panel={testId}
          onKeyDown={handlePanelKeyDown}
          ref={panelRef}
          role="menu"
          style={{
            top: position?.top ?? 0,
            left: position?.left ?? 0,
            visibility: position === null ? 'hidden' : 'visible',
          }}
        >
          {hasHostActions ? (
            <div className="flex flex-col gap-0.5" role="group">
              {children}
            </div>
          ) : null}
          {hasHostActions && hasCommands ? (
            <div className="my-0.5 h-px bg-slate-200 dark:bg-zinc-800" role="none" />
          ) : null}
          {items.map((item) => (
            <button
              className={item.tone === 'danger' ? DANGER_ITEM_CLASS : ITEM_CLASS}
              data-admin-row-menu-item={item.key}
              disabled={item.disabled === true}
              key={item.key}
              onClick={() => {
                close();
                item.onSelect();
              }}
              role="menuitem"
              type="button"
            >
              {item.label}
            </button>
          ))}
        </div>
      ) : null}
    </span>
  );
}

export { DANGER_ITEM_CLASS as ROW_ACTIONS_MENU_DANGER_ITEM_CLASS, ITEM_CLASS as ROW_ACTIONS_MENU_ITEM_CLASS };
