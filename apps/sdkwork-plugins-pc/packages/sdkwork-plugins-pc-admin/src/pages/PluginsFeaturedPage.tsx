import {
  useCallback,
  useEffect,
  useId,
  useMemo,
  useState,
  type FormEvent,
  type KeyboardEvent,
  type ReactNode,
} from 'react';

import { isBlank, trim } from '@sdkwork/utils';

import {
  deleteFeaturedShelf,
  listFeaturedShelves,
  listPlugins,
  upsertFeaturedShelf,
  type PluginRecord,
  type PluginsAdminFeaturedShelf,
  type UpsertFeaturedShelfCommand,
} from '../pluginsAdminService.ts';
import { usePluginsAdminCopy } from '../copy/pluginsAdminCopy.ts';
import { RoleMultiSelect } from '../components/RoleMultiSelect.tsx';
import { ConfirmModal, SurfaceDrawer } from '../components/SurfaceOverlay.tsx';
import { useFocusTrap } from '../components/useFocusTrap.ts';

/** Host geometry shared by every admin list page. */
const INPUT_CLASS = 'admin-control';
const LABEL_TEXT_CLASS = 'admin-field__label';
const SECONDARY_BUTTON_CLASS = 'admin-button admin-button--secondary';
const PRIMARY_BUTTON_CLASS = 'admin-button admin-button--primary';
const DANGER_BUTTON_CLASS = 'admin-button admin-button--danger';

/** The shelf code is the catalog's natural key, same shape as a category code. */
const SHELF_CODE_PATTERN = /^[a-z0-9][a-z0-9_-]{1,127}$/;
const INTEGER_PATTERN = /^-?\d+$/;

/** Candidates fetched into the name index for shelves that are already curated. */
const MEMBER_INDEX_PAGE_SIZE = 200;
/** Rows per request while the picker searches the catalog. */
const MEMBER_SEARCH_PAGE_SIZE = 50;

const VISIBILITY_OPTIONS = ['private', 'organization', 'tenant', 'public'] as const;
type VisibilityOption = (typeof VISIBILITY_OPTIONS)[number];

const SHELF_KINDS = ['item', 'collection'] as const;
type ShelfKind = (typeof SHELF_KINDS)[number];

type BadgeTone = 'neutral' | 'info' | 'success' | 'warning' | 'danger';

/** One member row of the editor; `itemKey` is the plugin key. */
interface ShelfMemberDraft {
  itemKey: string;
  displayName: string;
  displayDescription: string;
  installWithCollection: boolean;
}

type EditorState = { mode: 'create' } | { mode: 'edit'; shelf: PluginsAdminFeaturedShelf };

function isVisibilityOption(value: string): value is VisibilityOption {
  return (VISIBILITY_OPTIONS as readonly string[]).includes(value);
}

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

/** True for a renderable remote cover; Drive references are not rendered here. */
function isRemoteImage(value: string | undefined): value is string {
  return value !== undefined && /^https?:\/\//i.test(value);
}

/** Sort order for a new shelf: after the last one, never the default `0`. */
function nextSortOrder(shelves: readonly PluginsAdminFeaturedShelf[]): number {
  return shelves.reduce((max, shelf) => Math.max(max, shelf.sortOrder), 0) + 10;
}

function toMemberDrafts(items: PluginsAdminFeaturedShelf['items']): ShelfMemberDraft[] {
  return items
    .slice()
    .sort((left, right) => left.sortOrder - right.sortOrder)
    .map((item) => ({
      itemKey: item.itemKey,
      displayName: item.displayName ?? '',
      displayDescription: item.displayDescription ?? '',
      installWithCollection: item.installWithCollection,
    }));
}

function visibilityTone(visibility: VisibilityOption): BadgeTone {
  switch (visibility) {
    case 'public':
      return 'info';
    case 'private':
      return 'warning';
    default:
      return 'neutral';
  }
}

function Badge({
  tone,
  title,
  children,
}: {
  tone: BadgeTone;
  title?: string;
  children: ReactNode;
}) {
  return (
    <span className={`admin-badge admin-badge--${tone}`} title={title}>
      {children}
    </span>
  );
}

function Field({
  label,
  hint,
  children,
}: {
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <label className="admin-field">
      <span className={LABEL_TEXT_CLASS}>{label}</span>
      {children}
      {hint ? <span className="text-xs text-zinc-500">{hint}</span> : null}
    </label>
  );
}

export interface PluginsFeaturedPageProps {
  /** Tenant IAM role catalog; the role picker falls back to the built-in set. */
  assignableRoles?: readonly { code: string; label: string }[];
  /**
   * Incrementing counter; every change opens the create drawer once.
   *
   * The trigger belongs to the management page's tab strip, so the request is
   * a value the owner controls rather than a callback this page calls outwards.
   */
  createRequest?: number;
  /** Acknowledges a handled request so the owner can reset its counter. */
  onCreateRequestHandled?: () => void;
}

/**
 * Featured curation (`/backend/v3/api/plugins/featured_shelves` and the catalog read).
 *
 * A shelf is either a single placement (`kind=item`, exactly one member) or a
 * collection (`kind=collection`, one or more members shown in curation order).
 * Members are plugin keys: the catalog resolves them into its own records, so
 * the editor never copies plugin data onto the shelf.
 *
 * The page reuses the existing admin service: reads come from the catalog
 * (`listFeaturedShelves`), writes from the backend client
 * (`upsertFeaturedShelf` / `deleteFeaturedShelf`). It never builds transport.
 *
 * The composing host must therefore bind `getCatalogSdkClient` (the plugins app
 * SDK) in `configurePluginsAdminRuntime` as well as the backend client; without
 * that port the catalog read answers an empty list.
 */
export function PluginsFeaturedPage({
  assignableRoles,
  createRequest = 0,
  onCreateRequestHandled,
}: PluginsFeaturedPageProps = {}) {
  const copy = usePluginsAdminCopy();
  const [shelves, setShelves] = useState<PluginsAdminFeaturedShelf[]>([]);
  const [pluginIndex, setPluginIndex] = useState<PluginRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [editor, setEditor] = useState<EditorState | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<PluginsAdminFeaturedShelf | null>(null);
  const [reloadToken, setReloadToken] = useState(0);

  useEffect(() => {
    let active = true;
    setLoading(true);
    listFeaturedShelves('plugin')
      .then((records) => {
        if (!active) return;
        setShelves(records);
        setError(null);
      })
      .catch((cause: unknown) => {
        if (active) setError(errorMessage(cause));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [reloadToken]);

  /**
   * Name index for members that are already curated.
   *
   * The drawer's picker searches the catalog itself; this first page only lets
   * the member rows show a real plugin name before the operator opens the
   * picker. A failure here degrades to showing the plugin key.
   */
  useEffect(() => {
    let active = true;
    listPlugins({ page: 1, pageSize: MEMBER_INDEX_PAGE_SIZE })
      .then((page) => {
        if (active) setPluginIndex(page.items);
      })
      .catch(() => {
        if (active) setPluginIndex([]);
      });
    return () => {
      active = false;
    };
  }, []);

  // An owner-held request opens the create drawer, then the owner resets its
  // counter so the same token never reopens a drawer the operator closed.
  useEffect(() => {
    if (createRequest <= 0) return;
    setError(null);
    setNotice(null);
    setEditor({ mode: 'create' });
    onCreateRequestHandled?.();
  }, [createRequest, onCreateRequestHandled]);

  const reload = useCallback(() => {
    setReloadToken((token) => token + 1);
  }, []);

  const orderedShelves = useMemo(
    () =>
      shelves
        .slice()
        .sort(
          (left, right) =>
            left.sortOrder - right.sortOrder ||
            left.shelfCode.localeCompare(right.shelfCode),
        ),
    [shelves],
  );

  /**
   * Runs one shelf mutation and reports the failure back to the caller.
   *
   * The drawer keeps the operator's edits when the request fails, so the error
   * message has to travel back to the form instead of only reaching the list
   * behind the overlay.
   */
  const runAction = useCallback(
    async (action: () => Promise<unknown>, successNotice: string): Promise<string | null> => {
      setError(null);
      setNotice(null);
      setSaving(true);
      try {
        await action();
        setNotice(successNotice);
        reload();
        return null;
      } catch (cause: unknown) {
        const message = errorMessage(cause);
        setError(message);
        return message;
      } finally {
        setSaving(false);
      }
    },
    [reload],
  );

  const confirmDelete = () => {
    if (!deleteTarget) return;
    const target = deleteTarget;
    void runAction(
      () => deleteFeaturedShelf('plugin', target.shelfCode),
      copy.featured.notices.deleted(target.title),
    ).then((failure) => {
      if (failure === null) setDeleteTarget(null);
    });
  };

  return (
    <section className="embedded-fill-page">
      {/* No title header of its own: the management page's tab strip already
          names the view and carries the one create action, so the shelves start
          at the table instead of under a second title row. */}

      {error ? (
        <div role="alert" className="admin-alert admin-alert--error">
          {error}
        </div>
      ) : null}
      {notice ? (
        <div role="status" className="admin-alert admin-alert--success">
          {notice}
        </div>
      ) : null}

      <div className="data-surface">
        {/* No toolbar band either: the tab strip above is the only row between
            the page frame and the shelf table. */}
        <div className="table-frame">
          {orderedShelves.length === 0 ? (
            <div className="admin-list-state">
              <span>{loading ? copy.featured.loading : copy.featured.empty}</span>
              {!loading ? (
                <button
                  type="button"
                  className={PRIMARY_BUTTON_CLASS}
                  onClick={() => setEditor({ mode: 'create' })}
                >
                  {copy.featured.newShelf}
                </button>
              ) : null}
            </div>
          ) : (
            <table className="admin-list-table">
              <thead>
                <tr>
                  <th>{copy.featured.table.shelf}</th>
                  <th>{copy.featured.table.kind}</th>
                  <th>{copy.featured.table.members}</th>
                  <th>{copy.featured.table.sortOrder}</th>
                  <th title={copy.featured.accessHint}>{copy.featured.table.visibility}</th>
                  <th className="text-right">{copy.featured.table.actions}</th>
                </tr>
              </thead>
              <tbody>
                {orderedShelves.map((shelf) => {
                  const artworkUrl = isRemoteImage(shelf.artworkUrl)
                    ? shelf.artworkUrl
                    : undefined;
                  return (
                    <tr key={shelf.shelfCode}>
                      <td>
                        <div className="flex items-start gap-3">
                          {artworkUrl ? (
                            <img
                              src={artworkUrl}
                              alt=""
                              loading="lazy"
                              className="h-10 w-16 shrink-0 rounded object-cover"
                            />
                          ) : null}
                          <div className="min-w-0">
                            <span className="admin-list-table__primary">{shelf.title}</span>
                            <span className="admin-list-table__secondary font-mono">
                              {shelf.shelfCode}
                            </span>
                          </div>
                        </div>
                      </td>
                      <td>
                        <Badge tone={shelf.kind === 'collection' ? 'info' : 'neutral'}>
                          {copy.featured.kind[shelf.kind]}
                        </Badge>
                      </td>
                      <td className="tabular-nums">{shelf.items.length}</td>
                      <td className="tabular-nums">{shelf.sortOrder}</td>
                      <td>
                        <Badge
                          tone={visibilityTone(shelf.visibility)}
                          title={shelf.accessReported ? undefined : copy.featured.accessHint}
                        >
                          {shelf.accessReported
                            ? copy.labels.visibility[shelf.visibility]
                            : copy.featured.defaultVisibility}
                        </Badge>
                      </td>
                      <td>
                        <div className="flex flex-wrap justify-end gap-2">
                          <button
                            type="button"
                            className={SECONDARY_BUTTON_CLASS}
                            disabled={saving}
                            onClick={() => setEditor({ mode: 'edit', shelf })}
                          >
                            {copy.featured.actions.edit}
                          </button>
                          <button
                            type="button"
                            className={DANGER_BUTTON_CLASS}
                            disabled={saving}
                            onClick={() => setDeleteTarget(shelf)}
                          >
                            {copy.featured.actions.delete}
                          </button>
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>
      </div>

      {editor ? (
        <FeaturedShelfDrawer
          key={editor.mode === 'edit' ? `edit:${editor.shelf.shelfCode}` : 'create'}
          {...(editor.mode === 'edit' ? { shelf: editor.shelf } : {})}
          assignableRoles={assignableRoles}
          pluginIndex={pluginIndex}
          nextSortOrder={nextSortOrder(orderedShelves)}
          onClose={() => setEditor(null)}
          onSubmit={async (body) => {
            const creating = editor.mode === 'create';
            const failure = await runAction(
              () => upsertFeaturedShelf('plugin', body.shelfCode, body),
              creating
                ? copy.featured.notices.created(body.title)
                : copy.featured.notices.updated(body.title),
            );
            if (failure === null) {
              setEditor(null);
              return;
            }
            // The page already shows the real failure; the drawer needs its own
            // copy because the alert sits behind the overlay.
            throw new Error(failure);
          }}
        />
      ) : null}

      <ConfirmModal
        open={deleteTarget !== null}
        title={copy.featured.actions.delete}
        description={
          deleteTarget
            ? copy.featured.confirmDelete(deleteTarget.title, deleteTarget.shelfCode)
            : ''
        }
        confirmLabel={copy.featured.actions.delete}
        cancelLabel={copy.featured.form.cancel}
        busy={saving}
        onConfirm={confirmDelete}
        onCancel={() => setDeleteTarget(null)}
      />
    </section>
  );
}

interface FeaturedShelfDrawerProps {
  /** Existing shelf when editing; omitted when creating. */
  shelf?: PluginsAdminFeaturedShelf;
  /** Tenant IAM role catalog supplied by the host. */
  assignableRoles?: readonly { code: string; label: string }[];
  /** Catalog page used to resolve member names before the picker loads more. */
  pluginIndex: readonly PluginRecord[];
  /** Default sort order for a new shelf: after the last shelf. */
  nextSortOrder: number;
  onClose: () => void;
  onSubmit: (body: UpsertFeaturedShelfCommand) => Promise<unknown>;
}

/**
 * Create/edit drawer for one curated shelf.
 *
 * The whole shelf is submitted at once because the backend replaces its member
 * set: the drawer is the single place where copy, presentation kind, access and
 * the ordered members are assembled into that command.
 */
function FeaturedShelfDrawer({
  shelf,
  assignableRoles,
  pluginIndex,
  nextSortOrder: defaultSortOrder,
  onClose,
  onSubmit,
}: FeaturedShelfDrawerProps) {
  const copy = usePluginsAdminCopy();
  const isEdit = shelf !== undefined;
  const formId = useId();
  const [shelfCode, setShelfCode] = useState(shelf?.shelfCode ?? '');
  const [kind, setKind] = useState<ShelfKind>(shelf?.kind ?? 'item');
  const [title, setTitle] = useState(shelf?.title ?? '');
  const [description, setDescription] = useState(shelf?.description ?? '');
  const [artworkUrl, setArtworkUrl] = useState(shelf?.artworkUrl ?? '');
  const [sortOrder, setSortOrder] = useState(
    shelf ? String(shelf.sortOrder) : String(defaultSortOrder),
  );
  const [visibility, setVisibility] = useState<VisibilityOption>(shelf?.visibility ?? 'public');
  const [allowedRoleCodes, setAllowedRoleCodes] = useState<string[]>(
    shelf ? [...shelf.allowedRoleCodes] : [],
  );
  const [members, setMembers] = useState<ShelfMemberDraft[]>(() =>
    shelf ? toMemberDrafts(shelf.items) : [],
  );
  const [pickedPlugins, setPickedPlugins] = useState<PluginRecord[]>([]);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  const pluginByKey = useMemo(() => {
    const map = new Map<string, PluginRecord>();
    for (const plugin of pluginIndex) map.set(plugin.pluginKey, plugin);
    for (const plugin of pickedPlugins) map.set(plugin.pluginKey, plugin);
    return map;
  }, [pluginIndex, pickedPlugins]);

  const changeKind = (next: ShelfKind) => {
    setKind(next);
    // A single-item shelf holds exactly one member. Trimming on the switch keeps
    // the form from carrying a state the server has to reject.
    if (next === 'item') {
      setMembers((current) => current.slice(0, 1));
    }
  };

  const updateMember = (itemKey: string, patch: Partial<Omit<ShelfMemberDraft, 'itemKey'>>) => {
    setMembers((current) =>
      current.map((member) => (member.itemKey === itemKey ? { ...member, ...patch } : member)),
    );
  };

  const moveMember = (index: number, direction: -1 | 1) => {
    setMembers((current) => {
      const target = index + direction;
      const moved = current[index];
      const displaced = current[target];
      if (moved === undefined || displaced === undefined) return current;
      const next = current.slice();
      next[index] = displaced;
      next[target] = moved;
      return next;
    });
  };

  const removeMember = (itemKey: string) => {
    setMembers((current) => current.filter((member) => member.itemKey !== itemKey));
  };

  /** Applies a picker result, keeping the copy already typed on kept members. */
  const applyPickedPlugins = (keys: string[], records: readonly PluginRecord[]) => {
    setPickedPlugins((current) => {
      const merged = new Map(current.map((plugin) => [plugin.pluginKey, plugin]));
      for (const record of records) merged.set(record.pluginKey, record);
      return [...merged.values()];
    });
    setMembers((current) =>
      keys.map(
        (itemKey) =>
          current.find((member) => member.itemKey === itemKey) ?? {
            itemKey,
            displayName: '',
            displayDescription: '',
            installWithCollection: true,
          },
      ),
    );
  };

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const normalizedCode = isEdit && shelf ? shelf.shelfCode : trim(shelfCode);
    if (!isEdit && !SHELF_CODE_PATTERN.test(normalizedCode)) {
      setFormError(copy.featured.errors.shelfCodeInvalid);
      return;
    }
    const normalizedTitle = trim(title);
    if (normalizedTitle.length === 0) {
      setFormError(copy.featured.errors.titleRequired);
      return;
    }
    const normalizedSortOrder = trim(sortOrder);
    // The backend treats an omitted sort order as `0`, which would jump the
    // shelf to the top. An empty field therefore keeps the current position
    // (or the append position for a new shelf) instead of clearing it.
    let parsedSortOrder = shelf ? shelf.sortOrder : defaultSortOrder;
    if (normalizedSortOrder.length > 0) {
      if (!INTEGER_PATTERN.test(normalizedSortOrder)) {
        setFormError(copy.featured.errors.sortOrderInvalid);
        return;
      }
      const parsed = Number.parseInt(normalizedSortOrder, 10);
      if (!Number.isFinite(parsed)) {
        setFormError(copy.featured.errors.sortOrderInvalid);
        return;
      }
      parsedSortOrder = parsed;
    }
    if (kind === 'item' && members.length !== 1) {
      setFormError(copy.featured.errors.itemMemberRequired);
      return;
    }
    if (kind === 'collection' && members.length === 0) {
      setFormError(copy.featured.errors.collectionMemberRequired);
      return;
    }
    setSubmitting(true);
    setFormError(null);
    const body: UpsertFeaturedShelfCommand = {
      scope: 'plugin',
      shelfCode: normalizedCode,
      kind,
      title: normalizedTitle,
      description: isBlank(description) ? undefined : trim(description),
      artworkUrl: isBlank(artworkUrl) ? undefined : trim(artworkUrl),
      sortOrder: parsedSortOrder,
      visibility,
      allowedRoleCodes,
      members: members.map((member, index) => ({
        itemKey: member.itemKey,
        sortOrder: (index + 1) * 10,
        installWithCollection: kind === 'collection' ? member.installWithCollection : false,
        displayName: isBlank(member.displayName) ? undefined : trim(member.displayName),
        displayDescription: isBlank(member.displayDescription)
          ? undefined
          : trim(member.displayDescription),
      })),
    };
    void onSubmit(body)
      .catch((cause: unknown) => {
        setFormError(errorMessage(cause));
      })
      .finally(() => {
        setSubmitting(false);
      });
  };

  return (
    <SurfaceDrawer
      open
      title={
        isEdit && shelf
          ? copy.featured.form.editTitle(shelf.title)
          : copy.featured.form.createTitle
      }
      description={
        isEdit && shelf
          ? copy.featured.form.editSubtitle(shelf.shelfCode)
          : copy.featured.form.createSubtitle
      }
      onClose={() => {
        if (!submitting) onClose();
      }}
      footer={
        <div className="flex items-center justify-end gap-2">
          <button
            type="button"
            className={SECONDARY_BUTTON_CLASS}
            onClick={onClose}
            disabled={submitting}
          >
            {copy.featured.form.cancel}
          </button>
          <button type="submit" form={formId} className={PRIMARY_BUTTON_CLASS} disabled={submitting}>
            {isEdit ? copy.featured.form.save : copy.featured.form.create}
          </button>
        </div>
      }
    >
      <form id={formId} onSubmit={submit} className="grid gap-4">
        {formError ? (
          <p role="alert" className="text-sm text-red-400">
            {formError}
          </p>
        ) : null}

        <div className="grid gap-3 sm:grid-cols-2">
          <Field
            label={copy.featured.form.fields.shelfCode}
            hint={isEdit ? copy.featured.form.codeImmutable : undefined}
          >
            <input
              className={INPUT_CLASS}
              value={shelfCode}
              onChange={(event) => setShelfCode(event.target.value)}
              placeholder={copy.featured.form.placeholders.shelfCode}
              readOnly={isEdit}
              required
            />
          </Field>
          <div className="admin-field">
            <span className={LABEL_TEXT_CLASS}>{copy.featured.form.fields.kind}</span>
            <div
              className="admin-segmented"
              role="group"
              aria-label={copy.featured.form.fields.kind}
            >
              {SHELF_KINDS.map((option) => (
                <button
                  key={option}
                  type="button"
                  className="admin-segmented__item"
                  aria-pressed={kind === option}
                  disabled={submitting}
                  onClick={() => changeKind(option)}
                >
                  {copy.featured.kind[option]}
                </button>
              ))}
            </div>
            <span className="text-xs text-zinc-500">
              {kind === 'item'
                ? copy.featured.form.kindItemHint
                : copy.featured.form.kindCollectionHint}
            </span>
          </div>
        </div>

        <Field label={copy.featured.form.fields.title}>
          <input
            className={INPUT_CLASS}
            value={title}
            onChange={(event) => setTitle(event.target.value)}
            placeholder={copy.featured.form.placeholders.title}
            required
          />
        </Field>

        <Field label={copy.featured.form.fields.description}>
          <textarea
            className={`${INPUT_CLASS} min-h-20`}
            value={description}
            onChange={(event) => setDescription(event.target.value)}
            rows={3}
          />
        </Field>

        <Field
          label={copy.featured.form.fields.artworkUrl}
          hint={copy.featured.form.artworkHint}
        >
          <input
            className={INPUT_CLASS}
            value={artworkUrl}
            onChange={(event) => setArtworkUrl(event.target.value)}
            placeholder={copy.featured.form.placeholders.artworkUrl}
            inputMode="url"
          />
        </Field>

        <div className="grid gap-3 sm:grid-cols-2">
          <Field
            label={copy.featured.form.fields.sortOrder}
            hint={copy.featured.form.sortOrderHint}
          >
            <input
              className={INPUT_CLASS}
              value={sortOrder}
              onChange={(event) => setSortOrder(event.target.value)}
              placeholder={copy.featured.form.placeholders.sortOrder}
              inputMode="numeric"
            />
          </Field>
          <Field
            label={copy.featured.form.fields.visibility}
            hint={
              shelf === undefined || shelf.accessReported
                ? copy.featured.form.visibilityHint
                : copy.featured.accessHint
            }
          >
            <select
              className={INPUT_CLASS}
              value={visibility}
              onChange={(event) => {
                const next = event.target.value;
                if (isVisibilityOption(next)) setVisibility(next);
              }}
            >
              {VISIBILITY_OPTIONS.map((option) => (
                <option key={option} value={option}>
                  {copy.labels.visibility[option]}
                </option>
              ))}
            </select>
          </Field>
        </div>

        <RoleMultiSelect
          value={allowedRoleCodes}
          onChange={setAllowedRoleCodes}
          roles={assignableRoles}
          disabled={submitting}
        />

        <div className="grid gap-3 border-t border-zinc-800 pt-4">
          <div className="flex flex-wrap items-start justify-between gap-2">
            <div>
              <span className={`${LABEL_TEXT_CLASS} block`}>
                {copy.featured.form.fields.members}
              </span>
              <span className="text-xs text-zinc-500">
                {kind === 'item'
                  ? copy.featured.form.membersItemHint
                  : copy.featured.form.membersCollectionHint}
              </span>
            </div>
            <button
              type="button"
              className={SECONDARY_BUTTON_CLASS}
              disabled={submitting}
              onClick={() => setPickerOpen(true)}
            >
              {kind === 'item'
                ? members.length > 0
                  ? copy.featured.form.replaceMember
                  : copy.featured.form.addSingleMember
                : copy.featured.form.addMember}
            </button>
          </div>

          {members.length === 0 ? (
            <p className="text-sm text-zinc-500">{copy.featured.form.noMembers}</p>
          ) : (
            <ol className="grid gap-2">
              {members.map((member, index) => (
                <li
                  key={member.itemKey}
                  className="grid gap-2 rounded-md border border-zinc-700 bg-zinc-800/40 p-3"
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="min-w-0">
                      <span className="block text-sm font-medium text-zinc-100">
                        {pluginByKey.get(member.itemKey)?.name ?? member.itemKey}
                      </span>
                      <span className="block break-all font-mono text-xs text-zinc-500">
                        {member.itemKey}
                      </span>
                    </div>
                    <div className="flex shrink-0 items-center gap-1">
                      <button
                        type="button"
                        className={SECONDARY_BUTTON_CLASS}
                        aria-label={copy.featured.form.moveUp}
                        title={copy.featured.form.moveUp}
                        disabled={submitting || index === 0}
                        onClick={() => moveMember(index, -1)}
                      >
                        ↑
                      </button>
                      <button
                        type="button"
                        className={SECONDARY_BUTTON_CLASS}
                        aria-label={copy.featured.form.moveDown}
                        title={copy.featured.form.moveDown}
                        disabled={submitting || index === members.length - 1}
                        onClick={() => moveMember(index, 1)}
                      >
                        ↓
                      </button>
                      <button
                        type="button"
                        className={DANGER_BUTTON_CLASS}
                        aria-label={copy.featured.form.removeMember}
                        title={copy.featured.form.removeMember}
                        disabled={submitting}
                        onClick={() => removeMember(member.itemKey)}
                      >
                        ×
                      </button>
                    </div>
                  </div>
                  <label className="grid gap-1 text-xs">
                    <span>{copy.featured.form.displayName}</span>
                    <input
                      className={INPUT_CLASS}
                      value={member.displayName}
                      placeholder={pluginByKey.get(member.itemKey)?.name ?? member.itemKey}
                      onChange={(event) =>
                        updateMember(member.itemKey, { displayName: event.target.value })
                      }
                    />
                  </label>
                  <label className="grid gap-1 text-xs">
                    <span>{copy.featured.form.displayDescription}</span>
                    <textarea
                      className={`${INPUT_CLASS} min-h-16`}
                      value={member.displayDescription}
                      rows={2}
                      onChange={(event) =>
                        updateMember(member.itemKey, {
                          displayDescription: event.target.value,
                        })
                      }
                    />
                  </label>
                  {kind === 'collection' ? (
                    <label className="flex items-center gap-2 text-xs text-zinc-300">
                      <input
                        type="checkbox"
                        checked={member.installWithCollection}
                        onChange={(event) =>
                          updateMember(member.itemKey, {
                            installWithCollection: event.target.checked,
                          })
                        }
                      />
                      <span>{copy.featured.form.installWithCollection}</span>
                    </label>
                  ) : null}
                </li>
              ))}
            </ol>
          )}
          {kind === 'collection' ? (
            <p className="text-xs text-zinc-500">
              {copy.featured.form.installWithCollectionHint}
            </p>
          ) : null}
        </div>

        <FeaturedMemberPicker
          open={pickerOpen}
          singleSelect={kind === 'item'}
          selectedKeys={members.map((member) => member.itemKey)}
          knownPlugins={[...pluginByKey.values()]}
          onCancel={() => setPickerOpen(false)}
          onConfirm={(keys, records) => {
            setPickerOpen(false);
            applyPickedPlugins(keys, records);
          }}
        />
      </form>
    </SurfaceDrawer>
  );
}

/**
 * Catalog-backed member picker.
 *
 * Search runs against `listPlugins` instead of a client-side filter over one
 * page, so a large catalog stays reachable. The draft selection survives pages
 * and is committed only on confirm, matching the other admin pickers.
 */
function FeaturedMemberPicker({
  open,
  singleSelect,
  selectedKeys,
  knownPlugins,
  onCancel,
  onConfirm,
}: {
  open: boolean;
  singleSelect: boolean;
  selectedKeys: readonly string[];
  knownPlugins: readonly PluginRecord[];
  onCancel: () => void;
  onConfirm: (keys: string[], records: readonly PluginRecord[]) => void;
}) {
  const copy = usePluginsAdminCopy();
  const titleId = useId();
  const radioGroupName = useId();
  const [draft, setDraft] = useState<readonly string[]>(selectedKeys);
  const [keyword, setKeyword] = useState('');
  const [appliedKeyword, setAppliedKeyword] = useState('');
  const [plugins, setPlugins] = useState<PluginRecord[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [wasOpen, setWasOpen] = useState(open);
  const { containerRef, onKeyDown } = useFocusTrap<HTMLDivElement>(open, '[data-autofocus]');

  // Entering the dialog always starts from the committed selection.
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) {
      setDraft(selectedKeys);
      setKeyword('');
      setAppliedKeyword('');
      setError(null);
    }
  }

  useEffect(() => {
    const timer = window.setTimeout(() => setAppliedKeyword(keyword.trim()), 250);
    return () => window.clearTimeout(timer);
  }, [keyword]);

  useEffect(() => {
    if (!open) return undefined;
    let active = true;
    setLoading(true);
    setError(null);
    listPlugins({
      page: 1,
      pageSize: MEMBER_SEARCH_PAGE_SIZE,
      ...(appliedKeyword.length > 0 ? { q: appliedKeyword } : {}),
    })
      .then((page) => {
        if (!active) return;
        setPlugins(page.items);
      })
      .catch((cause: unknown) => {
        if (!active) return;
        setPlugins([]);
        setError(errorMessage(cause));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [open, appliedKeyword]);

  const knownByKey = useMemo(() => {
    const map = new Map<string, PluginRecord>();
    for (const plugin of knownPlugins) map.set(plugin.pluginKey, plugin);
    for (const plugin of plugins) map.set(plugin.pluginKey, plugin);
    return map;
  }, [knownPlugins, plugins]);

  if (!open) return null;

  function toggle(itemKey: string) {
    setDraft((current) => {
      if (singleSelect) {
        return current[0] === itemKey ? [] : [itemKey];
      }
      return current.includes(itemKey)
        ? current.filter((key) => key !== itemKey)
        : [...current, itemKey];
    });
  }

  function handlePanelKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      onCancel();
      return;
    }
    // The picker lives inside the shelf form; Enter in the search box must not
    // submit that outer form. The dialog has its own explicit confirm action.
    if (event.key === 'Enter' && event.target instanceof HTMLInputElement) {
      event.preventDefault();
      return;
    }
    onKeyDown(event);
  }

  return (
    <div
      className="sdkwork-selection-modal-root fixed inset-0 z-[70] flex items-center justify-center bg-black/60 p-4 backdrop-blur-[2px]"
      role="presentation"
    >
      <button
        type="button"
        tabIndex={-1}
        className="sdkwork-selection-modal-backdrop absolute inset-0 cursor-default"
        aria-label={copy.overlay.close}
        onClick={onCancel}
      />
      <div
        ref={containerRef}
        className="sdkwork-selection-modal-panel relative flex max-h-[80vh] w-full max-w-lg flex-col overflow-hidden rounded-lg border border-zinc-800 bg-zinc-900 shadow-2xl"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        onKeyDown={handlePanelKeyDown}
      >
        <header className="flex items-start justify-between gap-4 border-b border-zinc-800 px-5 py-4">
          <div className="min-w-0">
            <h3 id={titleId} className="text-base font-semibold text-zinc-100">
              {copy.featured.form.memberPickerTitle}
            </h3>
            <p className="mt-1 text-sm text-zinc-400">
              {copy.featured.form.memberPickerDescription}
            </p>
          </div>
          <button
            type="button"
            className="rounded p-1 text-lg leading-none text-zinc-400 hover:bg-zinc-800 hover:text-zinc-200"
            onClick={onCancel}
            aria-label={copy.overlay.close}
          >
            ×
          </button>
        </header>

        <div className="border-b border-zinc-800 px-5 py-3">
          <input
            type="search"
            value={keyword}
            onChange={(event) => setKeyword(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter') event.preventDefault();
            }}
            placeholder={copy.featured.form.memberSearchPlaceholder}
            aria-label={copy.featured.form.memberSearchPlaceholder}
            data-autofocus
            className="w-full rounded-md border border-zinc-700 bg-zinc-800/60 px-3 py-2 text-sm text-zinc-100 placeholder:text-zinc-500 focus:border-blue-500 focus:outline-none focus:ring-1 focus:ring-blue-500"
          />
        </div>

        <div className="min-h-0 flex-1 overflow-y-auto px-5 py-3">
          {draft.length > 0 ? (
            <div className="mb-3 flex flex-wrap gap-1.5">
              {draft.map((itemKey) => (
                <span
                  key={itemKey}
                  className="rounded-full bg-zinc-700/70 px-2 py-0.5 text-xs font-medium text-zinc-200"
                >
                  {knownByKey.get(itemKey)?.name ?? itemKey}
                </span>
              ))}
            </div>
          ) : null}
          {error ? (
            <p role="alert" className="px-2 py-6 text-center text-sm text-red-400">
              {copy.featured.form.memberPickerError}
            </p>
          ) : loading && plugins.length === 0 ? (
            <p className="px-2 py-6 text-center text-sm text-zinc-500">
              {copy.featured.form.memberPickerLoading}
            </p>
          ) : plugins.length === 0 ? (
            <p className="px-2 py-6 text-center text-sm text-zinc-500">
              {copy.featured.form.memberPickerEmpty}
            </p>
          ) : (
            <div className="grid gap-1">
              {plugins.map((plugin) => (
                <label
                  key={plugin.pluginKey}
                  className="flex items-start gap-2.5 rounded-md px-2.5 py-2 text-sm hover:bg-zinc-800/60"
                >
                  <input
                    type={singleSelect ? 'radio' : 'checkbox'}
                    name={singleSelect ? radioGroupName : undefined}
                    checked={draft.includes(plugin.pluginKey)}
                    onChange={() => toggle(plugin.pluginKey)}
                    className="mt-0.5 size-4 rounded border-zinc-600 bg-zinc-800"
                  />
                  <span className="min-w-0">
                    <span className="block text-zinc-200">{plugin.name}</span>
                    <span className="mt-0.5 block break-all font-mono text-xs text-zinc-500">
                      {plugin.pluginKey} · {copy.labels.status[plugin.status]}
                    </span>
                  </span>
                </label>
              ))}
            </div>
          )}
        </div>

        <footer className="flex flex-wrap items-center justify-between gap-3 border-t border-zinc-800 px-5 py-3">
          <span className="text-sm text-zinc-400">
            {copy.featured.form.selectedCount(draft.length)}
          </span>
          <div className="flex items-center gap-2">
            <button type="button" className={SECONDARY_BUTTON_CLASS} onClick={onCancel}>
              {copy.featured.form.cancel}
            </button>
            <button
              type="button"
              className={PRIMARY_BUTTON_CLASS}
              onClick={() => onConfirm([...draft], plugins)}
            >
              {copy.selection.confirm}
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
}
