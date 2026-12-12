import { useCallback, useEffect, useId, useMemo, useState, type FormEvent, type KeyboardEvent, type ReactNode } from 'react';

import { isBlank, trim } from '@sdkwork/utils';
import type {
  CreatePluginCategoryCommand,
  PluginArtifactSource,
  PluginCategoryRecord,
  PluginRecord,
  UpdatePluginCategoryCommand,
  VisibilityPolicyRecord,
} from '@sdkwork/plugins-backend-sdk';

import {
  createPlugin,
  createPluginCategory,
  deletePlugin,
  deletePluginCategory,
  getPluginsAdminDriveSdkClient,
  getVisibilityPolicy,
  listPluginCategories,
  listPlugins,
  movePluginCategory,
  setPluginCategoriesStatus,
  setPluginsStatus,
  updatePlugin,
  updatePluginCategory,
  updateVisibilityPolicy,
  type PluginsAdminListParams,
} from './pluginsAdminService.ts';
import { usePluginsAdminCopy, usePluginsAdminLocale, type PluginsAdminCopy } from './copy/pluginsAdminCopy.ts';
import {
  AdminListPagination,
  DEFAULT_ADMIN_LIST_PAGE_SIZE,
} from './components/AdminListPagination.tsx';
import { ArtifactSourceField } from './components/ArtifactSourceField.tsx';
import { CategorySelect } from './components/CategorySelect.tsx';
import { PluginImageFields, type PluginImageDraft } from './components/PluginImageFields.tsx';
import { PluginThumbnail } from './components/PluginThumbnail.tsx';
import { RoleMultiSelect } from './components/RoleMultiSelect.tsx';
import { RowActionsMenu } from './components/RowActionsMenu.tsx';
import { SurfaceDrawer, ConfirmModal } from './components/SurfaceOverlay.tsx';
import { PluginsFeaturedPage } from './pages/PluginsFeaturedPage.tsx';
import {
  isDirectImageUrl,
  pluginScreenshotCount,
  readPluginCatalogMedia,
  readPluginManifestMedia,
  screenshotsChanged,
  writePluginCatalogMedia,
} from './pluginMedia.ts';
import { createPluginCatalogImageUploadService } from './services/pluginCatalogImageUploadService.ts';

const IMPLEMENTATION_OPTIONS = [
  'sdkwork-native',
  'rig-rust',
  'openai-agents',
  'langchain',
  'langgraph',
  'crewai',
  'autogen',
  'semantic-kernel',
  'custom',
] as const;

const VISIBILITY_OPTIONS = ['private', 'organization', 'tenant', 'public'] as const;
const INSTALL_STATUS_OPTIONS = ['available', 'installed', 'disabled'] as const;
const LIFECYCLE_TARGETS = ['draft', 'active', 'disabled', 'archived'] as const;

/** Statuses the admin lifecycle filter offers; soft-deleted rows are never listable. */
const LIFECYCLE_FILTER_OPTIONS = LIFECYCLE_TARGETS;

/** Views offered by the plugin management page itself. */
const PLUGINS_PAGE_SECTIONS = ['catalog', 'featured'] as const;

type ImplementationOption = (typeof IMPLEMENTATION_OPTIONS)[number];
type VisibilityOption = (typeof VISIBILITY_OPTIONS)[number];
type LifecycleTarget = (typeof LIFECYCLE_TARGETS)[number];
type PluginsPageSection = (typeof PLUGINS_PAGE_SECTIONS)[number];

type TransitionLabelKey = 'activate' | 'disable' | 'archive';

type StatusTransition = {
  label: TransitionLabelKey;
  targetStatus: LifecycleTarget;
};

const STATUS_TRANSITIONS: Record<string, readonly StatusTransition[]> = {
  draft: [
    { label: 'activate', targetStatus: 'active' },
    { label: 'archive', targetStatus: 'archived' },
  ],
  active: [
    { label: 'disable', targetStatus: 'disabled' },
    { label: 'archive', targetStatus: 'archived' },
  ],
  disabled: [
    { label: 'activate', targetStatus: 'active' },
    { label: 'archive', targetStatus: 'archived' },
  ],
  archived: [{ label: 'activate', targetStatus: 'active' }],
};

/**
 * The lifecycle command that earns the row's inline button: enable or disable.
 *
 * Starting, stopping and re-enabling are the everyday switch an operator flips
 * while scanning the catalog. Archive is a different decision with a different
 * consequence, so it stays in the row's overflow menu together with delete
 * instead of competing for the same visual weight.
 */
function inlineStatusTransition(status: string): StatusTransition | undefined {
  return (STATUS_TRANSITIONS[status] ?? []).find(
    (transition) => transition.targetStatus === 'active' || transition.targetStatus === 'disabled',
  );
}

/** Lifecycle commands that are not the row's enable/disable switch. */
function overflowStatusTransitions(status: string): readonly StatusTransition[] {
  const inline = inlineStatusTransition(status);
  return (STATUS_TRANSITIONS[status] ?? []).filter((transition) => transition !== inline);
}

function isImplementationOption(value: string): value is ImplementationOption {
  return (IMPLEMENTATION_OPTIONS as readonly string[]).includes(value);
}

function isVisibilityOption(value: string): value is VisibilityOption {
  return (VISIBILITY_OPTIONS as readonly string[]).includes(value);
}

function errorMessage(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

function parseTags(value: string): string[] {
  return value
    .split(',')
    .map((tag) => trim(tag))
    .filter((tag) => tag.length > 0);
}

function parseManifest(
  value: string,
  copy: PluginsAdminCopy,
): Record<string, unknown> | string {
  if (isBlank(value)) {
    return {};
  }
  try {
    const parsed: unknown = JSON.parse(value);
    if (parsed === null || typeof parsed !== 'object' || Array.isArray(parsed)) {
      return copy.errors.manifestNotObject;
    }
    return parsed as Record<string, unknown>;
  } catch {
    return copy.errors.manifestNotJson;
  }
}

/**
 * Presentational hooks owned by the host admin shell.
 *
 * The list surface, the control geometry (`--admin-control-height`) and the
 * query toolbar are defined once by the composing application, so inputs,
 * selects, segmented switches and buttons in every admin list page share one
 * height and one card surface without this block re-declaring colors.
 */
const INPUT_CLASS = 'admin-control';
const LABEL_TEXT_CLASS = 'admin-field__label';
const SECONDARY_BUTTON_CLASS = 'admin-button admin-button--secondary';
const PRIMARY_BUTTON_CLASS = 'admin-button admin-button--primary';
const DANGER_BUTTON_CLASS = 'admin-button admin-button--danger';

type BadgeTone = 'neutral' | 'info' | 'success' | 'warning' | 'danger';

function Badge({ tone, children }: { tone: BadgeTone; children: ReactNode }) {
  return <span className={`admin-badge admin-badge--${tone}`}>{children}</span>;
}

/**
 * Lifecycle, visibility and install state read as tones instead of raw text.
 *
 * `active` and `installed` are the healthy states; `draft`/`public` are
 * informational; `disabled`/`archived` are attention states. Unknown values
 * fall back to the neutral tone rather than inventing a color.
 */
function statusTone(status: string): BadgeTone {
  switch (status) {
    case 'active':
      return 'success';
    case 'draft':
      return 'info';
    case 'disabled':
      return 'warning';
    default:
      return 'neutral';
  }
}

function visibilityTone(visibility: string): BadgeTone {
  return visibility === 'public' ? 'info' : 'neutral';
}

function installTone(installStatus: string): BadgeTone {
  switch (installStatus) {
    case 'installed':
      return 'success';
    case 'disabled':
      return 'warning';
    default:
      return 'neutral';
  }
}

/**
 * Category cell label: the registry name when the code resolves, the raw code
 * otherwise, and the "uncategorized" copy when the record carries no category.
 */
function categoryLabel(
  categories: readonly PluginCategoryRecord[],
  code: string | null | undefined,
  fallback: string,
): string {
  if (!code) {
    return fallback;
  }
  return categories.find((category) => category.categoryCode === code)?.name ?? code;
}

/**
 * Wire timestamps are ISO-8601 strings; show them in the operator's locale
 * instead of the raw value, and keep the raw value in the `title` attribute so
 * the exact instant is still available on hover.
 */
function formatTimestamp(value: string, locale: 'en' | 'zh'): string {
  const parsed = new Date(value);
  if (Number.isNaN(parsed.getTime())) {
    return value;
  }
  return new Intl.DateTimeFormat(locale === 'zh' ? 'zh-CN' : 'en-US', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  }).format(parsed);
}

/**
 * Rows matching the active query across every page.
 *
 * `pageInfo.totalItems` is an `int64` wire field, so the generated client types
 * it as a decimal string (API_SPEC §13.6). It is a row count, never an
 * identifier, so it is the one int64 the list may turn into a number to size the
 * pagination bar; a missing or malformed value degrades to `0` instead of
 * rendering `NaN`.
 */
function pageInfoTotalItems(pageInfo: { totalItems?: string } | undefined): number {
  const parsed = Number.parseInt(pageInfo?.totalItems ?? '', 10);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : 0;
}

/**
 * Last page that still renders a row for `total` rows at `pageSize`.
 *
 * Both lists clamp the requested page onto it when a filtered result set,
 * a deletion or a page-size change shrinks the rows under the current page.
 */
function lastPageFor(totalItems: number, pageSize: number): number {
  return Math.max(1, Math.ceil(Math.max(0, totalItems) / Math.max(1, pageSize)));
}

function Field({
  label,
  children,
  layout = 'inline',
}: {
  label: string;
  children: ReactNode;
  /**
   * `inline` puts the label in a fixed leading column beside the control so a
   * stack of fields reads as one aligned form. `stacked` keeps the label above
   * the control for a field that needs the whole drawer width.
   */
  layout?: 'inline' | 'stacked';
}) {
  return (
    <label className={layout === 'stacked' ? 'admin-field--stacked' : 'admin-field--inline'}>
      <span className={LABEL_TEXT_CLASS}>{label}</span>
      {children}
    </label>
  );
}

/**
 * Cloud Router admin-console surface for managed plugins, owned by
 * sdkwork-plugins and consumed cross-repo through the backend-api surface
 * (`/backend/v3/api/plugins`).
 *
 * The host must bind `configurePluginsAdminRuntime({ getBackendSdkClient })`
 * before this page renders; the block never constructs transport itself.
 */
export interface PluginsPageProps {
  /**
   * IAM role codes of the signed-in operator.
   *
   * The page offers the catalog's role-scope switch with them: `All data`
   * lists the whole tenant catalog, `My roles` keeps the records this operator
   * can reach. Without role codes the switch stays on `All data`, because a
   * scope the host cannot name would silently empty the table.
   */
  roleCodes?: readonly string[];
  /** Tenant IAM role catalog; the picker falls back to the built-in set. */
  assignableRoles?: readonly { code: string; label: string }[];
  /**
   * Host-provided curated-placement actions for one plugin row.
   *
   * "Set featured" and "add to collection" are console-level placements owned
   * by the composing host, so the catalog renders the slot it fills instead of
   * reaching into another package's transport.
   */
  pluginActions?: (plugin: PluginRecord) => ReactNode;
}

/**
 * Active category options for the filter select.
 *
 * A category that was active when it was selected can be archived later; the
 * select must keep showing that value instead of silently rendering blank
 * while the list stays filtered by it. The retained option carries the code as
 * its label, because the registry no longer publishes a name for an archived
 * row in this view.
 */
function activeCategoryOptions(
  categories: readonly PluginCategoryRecord[],
  selected: string,
): { value: string; label: string }[] {
  const options = categories
    .filter((category) => category.lifecycleStatus === 'active')
    .slice()
    .sort((left, right) => left.sortOrder - right.sortOrder)
    .map((category) => ({ value: category.categoryCode, label: category.name }));
  if (selected.length > 0 && !options.some((option) => option.value === selected)) {
    const retained = categories.find((category) => category.categoryCode === selected);
    options.push({ value: selected, label: retained?.name ?? selected });
  }
  return options;
}

export function PluginsPage({
  roleCodes = [],
  assignableRoles,
  pluginActions,
}: PluginsPageProps = {}) {
  const copy = usePluginsAdminCopy();
  const locale = usePluginsAdminLocale();
  /**
   * Which view the page shows. The catalog stays the default; the featured
   * view is embedded here so curation is reachable from the management page
   * itself, while the standalone featured route keeps its own entry point.
   */
  const [section, setSection] = useState<PluginsPageSection>('catalog');
  /**
   * Bumped by the tab strip's "new featured shelf" action.
   *
   * The curation panel owns its own drawer and transport, so creating one is a
   * signal rather than a second implementation: the page only transports the
   * operator's click into the panel that already knows how to create.
   */
  const [featuredCreateRequest, setFeaturedCreateRequest] = useState(0);
  const [records, setRecords] = useState<PluginRecord[]>([]);
  const [categories, setCategories] = useState<PluginCategoryRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [createOpen, setCreateOpen] = useState(false);
  const [editTarget, setEditTarget] = useState<PluginRecord | null>(null);
  const [reloadToken, setReloadToken] = useState(0);
  const [keyword, setKeyword] = useState('');
  /**
   * The keyword that actually reaches the list endpoint.
   *
   * Typing must not fire one request per keystroke: the list runs straight
   * against the backend and re-renders the whole table, so the field is
   * debounced by 250 ms before it becomes part of the request parameters.
   */
  const [appliedKeyword, setAppliedKeyword] = useState('');
  const [categoryCode, setCategoryCode] = useState('');
  const [lifecycleFilter, setLifecycleFilter] = useState('');
  const [bulkTarget, setBulkTarget] = useState<'active' | 'disabled' | null>(null);
  const [bulkSaving, setBulkSaving] = useState(false);
  /** 1-based page requested from the list endpoint. */
  const [page, setPage] = useState(1);
  /** Rows requested per page; the bar offers the shared size options. */
  const [pageSize, setPageSize] = useState(DEFAULT_ADMIN_LIST_PAGE_SIZE);
  /** Rows matching the active query across every page (`pageInfo.totalItems`). */
  const [totalItems, setTotalItems] = useState(0);
  const [policy, setPolicy] = useState<VisibilityPolicyRecord | null>(null);
  const [policySaving, setPolicySaving] = useState(false);

  useEffect(() => {
    let active = true;
    getVisibilityPolicy()
      .then((record) => {
        if (active) setPolicy(record);
      })
      .catch((cause: unknown) => {
        if (active) setError(cause instanceof Error ? cause.message : String(cause));
      });
    return () => {
      active = false;
    };
  }, []);

  async function toggleRoleRestriction(enabled: boolean) {
    if (!policy) return;
    setPolicySaving(true);
    setError(null);
    try {
      setPolicy(
        await updateVisibilityPolicy({
          roleRestrictionEnabled: enabled,
          expectedVersion: policy.version,
        }),
      );
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setPolicySaving(false);
    }
  }

  /**
   * The applied keyword is the one that reaches the list endpoint, so the page
   * restarts there: a new query renumbers the result set, and keeping the old
   * page would land on rows the query no longer has.
   */
  useEffect(() => {
    const timer = window.setTimeout(() => {
      setAppliedKeyword(keyword);
      setPage(1);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [keyword]);

  const listParams = useMemo<PluginsAdminListParams | undefined>(() => {
    // The table pages on the server: `page`/`pageSize` bound the requested
    // window and `pageInfo.totalItems` reports the size of the whole filtered
    // set, so the page no longer has to over-fetch to stay complete.
    const params: NonNullable<PluginsAdminListParams> = { page, pageSize };
    if (appliedKeyword.trim().length > 0) {
      params.q = appliedKeyword;
    }
    if (categoryCode.length > 0) {
      params.categoryCode = categoryCode;
    }
    if (lifecycleFilter.length > 0) {
      params.lifecycleStatus = lifecycleFilter as NonNullable<
        PluginsAdminListParams
      >['lifecycleStatus'];
    }
    return params;
  }, [page, pageSize, appliedKeyword, categoryCode, lifecycleFilter]);

  const reload = useCallback(() => {
    setReloadToken((token) => token + 1);
  }, []);

  /** True when a query control narrows the list, so the empty state can say so. */
  const filtersActive =
    appliedKeyword.trim().length > 0 || categoryCode.length > 0 || lifecycleFilter.length > 0;

  const clearFilters = useCallback(() => {
    setKeyword('');
    setAppliedKeyword('');
    setCategoryCode('');
    setLifecycleFilter('');
    setPage(1);
  }, []);

  useEffect(() => {
    let active = true;
    setLoading(true);
    Promise.all([
      listPlugins(listParams),
      // The category filter needs the full registry, not the default window.
      listPluginCategories({ pageSize: 200 }),
    ])
      .then(([pluginPage, categoryPage]) => {
        if (!active) return;
        const total = pageInfoTotalItems(pluginPage.pageInfo);
        setRecords(pluginPage.items);
        setCategories(categoryPage.items);
        setTotalItems(total);
        setError(null);
        // A deletion, a narrowed filter or a larger page size can leave the
        // current page past the end of the result set: fall back to the last
        // populated page. The clamp targets a page the response already
        // covers, so the follow-up load is in range and cannot loop.
        const lastPage = lastPageFor(total, pageSize);
        if (page > lastPage) {
          setPage(lastPage);
        }
      })
      .catch((cause: unknown) => {
        if (!active) return;
        setError(errorMessage(cause));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [reloadToken, listParams, page, pageSize]);

  /**
   * A different page size renumbers every row, so the list restarts at page 1.
   */
  const changePageSize = (next: number) => {
    setPageSize(next);
    setPage(1);
  };

  const runAction = useCallback(
    async (action: () => Promise<unknown>, successNotice: string): Promise<boolean> => {
      setError(null);
      setNotice(null);
      try {
        await action();
        setNotice(successNotice);
        reload();
        return true;
      } catch (cause: unknown) {
        setError(errorMessage(cause));
        return false;
      }
    },
    [reload],
  );

  /** Tenant-wide bulk flip in one backend statement, narrowed to the
   * category filter when one is selected. */
  const confirmBulkStatus = useCallback(async () => {
    if (!bulkTarget) {
      return;
    }
    setBulkSaving(true);
    setError(null);
    setNotice(null);
    try {
      const result = await setPluginsStatus({
        lifecycleStatus: bulkTarget,
        ...(categoryCode.length > 0 ? { categoryCode } : {}),
      });
      setNotice(copy.plugins.bulk.done(result.updated_count, copy.labels.status[bulkTarget]));
      setBulkTarget(null);
      setPage(1);
      reload();
    } catch (cause: unknown) {
      setError(errorMessage(cause));
    } finally {
      setBulkSaving(false);
    }
  }, [bulkTarget, categoryCode, copy, reload]);

  const bulkScopeLabel =
    categoryCode.length > 0
      ? copy.plugins.bulk.scopeCategory(categoryCode)
      : copy.plugins.bulk.scopeAll;

  const handleDelete = useCallback(
    (record: PluginRecord) => {
      const confirmed = window.confirm(
        copy.plugins.confirmDelete(record.name, record.pluginKey),
      );
      if (!confirmed) {
        return;
      }
      void runAction(
        () => deletePlugin(record.pluginKey),
        copy.plugins.notices.deleted(record.name),
      );
    },
    [runAction, copy],
  );

  /**
   * Page-level view switch.
   *
   * It is a segmented switch rather than a routed tab: the standalone featured
   * route still exists, and this control only swaps the content of the
   * management page without touching the catalog state above.
   */
  /*
   * One control row: the section switch on the left, the active section's
   * primary action on the right. The page title and its description were
   * dropped — the selected tab already names the section and the host
   * breadcrumb repeats the route, so a title band only cost vertical space
   * above the table. Each section publishes its one create action here, so
   * the featured panel renders no second header row above its table.
   */

  /**
   * Tab strip keyboard pattern (WAI-ARIA tabs, automatic activation): the
   * arrow keys move both focus and selection, Home/End jump to the ends, and
   * the roving tabindex on the tabs keeps the strip to a single tab stop.
   * Every tabbed admin page (experts, skills, plugins, MCP) ships the same
   * strip, so the key map is identical on all four.
   */
  const handleTabListKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (!['ArrowRight', 'ArrowLeft', 'Home', 'End'].includes(event.key)) {
      return;
    }
    const tabs = Array.from(event.currentTarget.querySelectorAll<HTMLElement>('[role="tab"]'));
    const current = tabs.findIndex((tab) => tab.getAttribute('aria-selected') === 'true');
    if (current < 0 || tabs.length === 0) {
      return;
    }
    let next = current;
    if (event.key === 'ArrowRight') {
      next = (current + 1) % tabs.length;
    } else if (event.key === 'ArrowLeft') {
      next = (current - 1 + tabs.length) % tabs.length;
    } else if (event.key === 'Home') {
      next = 0;
    } else {
      next = tabs.length - 1;
    }
    event.preventDefault();
    tabs[next]?.focus();
    tabs[next]?.click();
  };

  const pageHeader = (
    <div className="admin-page-tabs">
      <nav
        className="admin-page-tabs__list"
        role="tablist"
        aria-label={copy.plugins.sections.label}
        onKeyDown={handleTabListKeyDown}
      >
        {PLUGINS_PAGE_SECTIONS.map((option) => (
          <button
            key={option}
            id={`plugins-admin-tab-${option}`}
            type="button"
            role="tab"
            aria-selected={section === option}
            aria-controls={`plugins-admin-tabpanel-${option}`}
            tabIndex={section === option ? 0 : -1}
            className="admin-page-tabs__tab"
            onClick={() => setSection(option)}
          >
            {option === 'catalog'
              ? copy.plugins.sections.catalog
              : copy.plugins.sections.featured}
          </button>
        ))}
      </nav>
      <div className="admin-page-tabs__actions">
        {section === 'catalog' ? (
          <>
            <button
              type="button"
              className="admin-button admin-button--secondary"
              disabled={bulkSaving}
              onClick={() => setBulkTarget('active')}
            >
              {copy.plugins.bulk.enableAll}
            </button>
            <button
              type="button"
              className="admin-button admin-button--secondary"
              disabled={bulkSaving}
              onClick={() => setBulkTarget('disabled')}
            >
              {copy.plugins.bulk.disableAll}
            </button>
            <button
              type="button"
              className="admin-button admin-button--primary"
              onClick={() => setCreateOpen(true)}
            >
              {copy.plugins.newPlugin}
            </button>
          </>
        ) : (
          <button
            type="button"
            className="admin-button admin-button--primary"
            onClick={() => setFeaturedCreateRequest((request) => request + 1)}
          >
            {copy.featured.newShelf}
          </button>
        )}
      </div>
    </div>
  );

  if (section === 'featured') {
    return (
      <section className="embedded-fill-page">
        {pageHeader}
        <div
          className="admin-page-tabs__panel"
          role="tabpanel"
          id="plugins-admin-tabpanel-featured"
          aria-labelledby="plugins-admin-tab-featured"
        >
          <PluginsFeaturedPage
            assignableRoles={assignableRoles}
            createRequest={featuredCreateRequest}
            onCreateRequestHandled={() => setFeaturedCreateRequest(0)}
          />
        </div>
      </section>
    );
  }

  return (
    <section className="embedded-fill-page">
      {pageHeader}

      <div
        className="admin-page-tabs__panel"
        role="tabpanel"
        id="plugins-admin-tabpanel-catalog"
        aria-labelledby="plugins-admin-tab-catalog"
      >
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
        <div className="admin-list-toolbar">
          <div className="admin-list-toolbar__filters">
            <label className="admin-field admin-field--search">
              <span className={LABEL_TEXT_CLASS}>{copy.plugins.filterLabel}</span>
              <input
                className={INPUT_CLASS}
                value={keyword}
                onChange={(event) => setKeyword(event.target.value)}
                placeholder={copy.plugins.filterPlaceholder}
              />
            </label>
            <label className="admin-field admin-field--compact">
              <span className={LABEL_TEXT_CLASS}>{copy.plugins.filters.categoryLabel}</span>
              <select
                className={INPUT_CLASS}
                value={categoryCode}
                onChange={(event) => {
                  setCategoryCode(event.target.value);
                  setPage(1);
                }}
              >
                <option value="">{copy.plugins.filters.allCategories}</option>
                {activeCategoryOptions(categories, categoryCode).map((category) => (
                  <option key={category.value} value={category.value}>
                    {category.label}
                  </option>
                ))}
              </select>
            </label>
            <label className="admin-field admin-field--compact">
              <span className={LABEL_TEXT_CLASS}>{copy.plugins.filters.lifecycleLabel}</span>
              <select
                className={INPUT_CLASS}
                value={lifecycleFilter}
                onChange={(event) => {
                  setLifecycleFilter(event.target.value);
                  setPage(1);
                }}
              >
                <option value="">{copy.plugins.filters.allLifecycles}</option>
                {LIFECYCLE_FILTER_OPTIONS.map((status) => (
                  <option key={status} value={status}>
                    {copy.labels.status[status]}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <div className="admin-list-toolbar__actions">
            {/* Tenant policy: off keeps the catalog identical for every viewer;
                on narrows each restricted plugin to its granted IAM roles. The
                server enforces it, so this is a governance decision, not a
                client filter — but it is a single switch, so it belongs at the
                right end of the catalog's own header band. */}
            <label className="admin-policy-toggle">
              <input
                type="checkbox"
                checked={policy?.roleRestrictionEnabled ?? false}
                disabled={!policy || policySaving}
                onChange={(event) => {
                  void toggleRoleRestriction(event.target.checked);
                }}
              />
              <span className="admin-policy-toggle__label">
                {copy.plugins.visibilityPolicy.title}
              </span>
              <span className="admin-policy-toggle__state" aria-live="polite">
                {!policy
                  ? copy.plugins.visibilityPolicy.loading
                  : policySaving
                    ? copy.plugins.visibilityPolicy.saving
                    : policy.roleRestrictionEnabled
                      ? copy.plugins.visibilityPolicy.stateOn
                      : copy.plugins.visibilityPolicy.stateOff}
              </span>
              <span className="admin-policy-toggle__hint">
                {policy?.roleRestrictionEnabled
                  ? copy.plugins.visibilityPolicy.on
                  : copy.plugins.visibilityPolicy.off}
              </span>
            </label>
            <button
              type="button"
              className={SECONDARY_BUTTON_CLASS}
              onClick={reload}
              disabled={loading}
            >
              {copy.plugins.refresh}
            </button>
          </div>
        </div>

        <div className="table-frame">
          {records.length === 0 ? (
            <div className="admin-list-state">
              <span>
                {loading
                  ? copy.plugins.loading
                  : filtersActive
                    ? copy.plugins.emptyFiltered
                    : copy.plugins.empty}
              </span>
              {!loading && filtersActive ? (
                <button type="button" className={SECONDARY_BUTTON_CLASS} onClick={clearFilters}>
                  {copy.plugins.clearFilters}
                </button>
              ) : null}
            </div>
          ) : (
            <table className="admin-list-table">
              <thead>
                <tr>
                  <th>{copy.plugins.table.plugin}</th>
                  <th>{copy.plugins.table.category}</th>
                  <th>{copy.plugins.table.implementation}</th>
                  <th>{copy.plugins.table.visibility}</th>
                  <th>{copy.plugins.table.roles}</th>
                  <th>{copy.plugins.table.status}</th>
                  <th>{copy.plugins.table.install}</th>
                  <th>{copy.plugins.table.version}</th>
                  <th>{copy.plugins.table.updated}</th>
                  <th className="text-right">{copy.plugins.table.actions}</th>
                </tr>
              </thead>
              <tbody>
                {records.map((record) => (
                  <tr key={record.id}>
                    <td>
                      <div className="flex items-center gap-3">
                        <PluginThumbnail record={record} />
                        <span className="flex min-w-0 flex-col gap-1">
                          <span className="flex flex-wrap items-center gap-2">
                            <span className="admin-list-table__primary">{record.name}</span>
                            {pluginScreenshotCount(record) > 0 ? (
                              <Badge tone="neutral">
                                {copy.pluginForm.images.screenshotsBadge(
                                  pluginScreenshotCount(record),
                                )}
                              </Badge>
                            ) : null}
                          </span>
                          <span className="admin-list-table__secondary font-mono">
                            {record.pluginKey}
                          </span>
                        </span>
                      </div>
                    </td>
                    <td>
                      {categoryLabel(categories, record.categoryCode, copy.pluginForm.uncategorized)}
                    </td>
                    <td>
                      <code className="font-mono text-xs">{record.implementationType}</code>
                    </td>
                    <td>
                      <Badge tone={visibilityTone(record.visibility)}>
                        {copy.labels.visibility[record.visibility]}
                      </Badge>
                    </td>
                    <td>
                      {record.allowedRoleCodes.length === 0
                        ? copy.roles.allRoles
                        : record.allowedRoleCodes.join(', ')}
                    </td>
                    <td>
                      <Badge tone={statusTone(record.status)}>
                        {copy.labels.status[record.status]}
                      </Badge>
                    </td>
                    <td>
                      <Badge tone={installTone(record.installStatus)}>
                        {copy.labels.installStatus[record.installStatus]}
                      </Badge>
                    </td>
                    <td className="text-xs">{record.versionLabel}</td>
                    <td className="text-xs" title={record.updatedAt}>
                      {formatTimestamp(record.updatedAt, locale)}
                    </td>
                    <td>
                      <div className="flex flex-wrap justify-end gap-2">
                        <button
                          type="button"
                          className={SECONDARY_BUTTON_CLASS}
                          onClick={() => setEditTarget(record)}
                        >
                          {copy.plugins.actions.edit}
                        </button>
                        {(() => {
                          const transition = inlineStatusTransition(record.status);
                          if (!transition) return null;
                          return (
                            <button
                              type="button"
                              className={SECONDARY_BUTTON_CLASS}
                              onClick={() =>
                                void runAction(
                                  () =>
                                    updatePlugin(record.pluginKey, {
                                      lifecycleStatus: transition.targetStatus,
                                    }),
                                  copy.plugins.notices.statusChanged(
                                    record.name,
                                    copy.labels.status[transition.targetStatus],
                                  ),
                                )
                              }
                            >
                              {copy.plugins.transitions[transition.label]}
                            </button>
                          );
                        })()}
                        <RowActionsMenu
                          items={[
                            ...overflowStatusTransitions(record.status).map((transition) => ({
                              key: `status-${transition.label}`,
                              label: copy.plugins.transitions[transition.label],
                              onSelect: () =>
                                void runAction(
                                  () =>
                                    updatePlugin(record.pluginKey, {
                                      lifecycleStatus: transition.targetStatus,
                                    }),
                                  copy.plugins.notices.statusChanged(
                                    record.name,
                                    copy.labels.status[transition.targetStatus],
                                  ),
                                ),
                            })),
                            {
                              key: 'delete',
                              label: copy.plugins.actions.delete,
                              tone: 'danger',
                              onSelect: () => handleDelete(record),
                            },
                          ]}
                          label={copy.plugins.actions.more}
                          testId="plugin-catalog"
                        >
                          {pluginActions?.(record)}
                        </RowActionsMenu>
                      </div>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
        {records.length > 0 ? (
          <AdminListPagination
            page={page}
            pageSize={pageSize}
            itemCount={records.length}
            totalItems={totalItems}
            hasNextPage={page * pageSize < totalItems}
            copy={copy.pagination}
            disabled={loading}
            onPageChange={setPage}
            onPageSizeChange={changePageSize}
          />
        ) : null}
      </div>

      {createOpen ? (
        <PluginEditorDrawer
          mode="create"
          categories={categories}
          assignableRoles={assignableRoles}
          onClose={() => setCreateOpen(false)}
          onSubmit={async (body) => {
            const succeeded = await runAction(
              () => createPlugin(body),
              copy.plugins.notices.created,
            );
            if (succeeded) {
              setCreateOpen(false);
            }
          }}
        />
      ) : null}
      {editTarget ? (
        <PluginEditorDrawer
          mode="edit"
          record={editTarget}
          categories={categories}
          assignableRoles={assignableRoles}
          onClose={() => setEditTarget(null)}
          onSubmit={async (body) => {
            const succeeded = await runAction(
              () => updatePlugin(editTarget.pluginKey, body),
              copy.plugins.notices.updated(editTarget.name),
            );
            if (succeeded) {
              setEditTarget(null);
            }
          }}
        />
      ) : null}

      </div>

      <ConfirmModal
        open={bulkTarget != null}
        title={
          bulkTarget === 'active'
            ? copy.plugins.bulk.enableAllTitle
            : copy.plugins.bulk.disableAllTitle
        }
        description={
          bulkTarget === 'active'
            ? copy.plugins.bulk.enableAllDescription(bulkScopeLabel)
            : copy.plugins.bulk.disableAllDescription(bulkScopeLabel)
        }
        confirmLabel={
          bulkTarget === 'active' ? copy.plugins.bulk.enableAll : copy.plugins.bulk.disableAll
        }
        cancelLabel={copy.selection.cancel}
        busy={bulkSaving}
        tone="default"
        onCancel={() => setBulkTarget(null)}
        onConfirm={() => {
          void confirmBulkStatus();
        }}
      />
    </section>
  );
}

type PluginEditorDrawerProps = (
  | {
      mode: 'create';
      categories: PluginCategoryRecord[];
      onClose: () => void;
      onSubmit: (body: Parameters<typeof createPlugin>[0]) => Promise<unknown>;
    }
  | {
      mode: 'edit';
      record: PluginRecord;
      categories: PluginCategoryRecord[];
      onClose: () => void;
      onSubmit: (body: Parameters<typeof updatePlugin>[1]) => Promise<unknown>;
    }
) & {
  /** Tenant IAM role catalog supplied by the host. */
  assignableRoles?: readonly { code: string; label: string }[];
};

/**
 * Create/edit drawer shared by both plugin mutations.
 *
 * Category and role assignment use the same single-row modal pickers as the
 * Skills admin surface, and the artifact section uses the same three-mode
 * source editor (Drive archive, Drive directory, Git repository).
 */
function PluginEditorDrawer(props: PluginEditorDrawerProps) {
  const copy = usePluginsAdminCopy();
  const isEdit = props.mode === 'edit';
  const record = isEdit ? props.record : null;
  const formId = useId();
  const [pluginKey, setPluginKey] = useState(record?.pluginKey ?? '');
  const [name, setName] = useState(record?.name ?? '');
  const [description, setDescription] = useState(record?.description ?? '');
  const [categoryCode, setCategoryCode] = useState(record?.categoryCode ?? '');
  const [versionLabel, setVersionLabel] = useState(record?.versionLabel ?? '0.0.1');
  const [provider, setProvider] = useState(record?.provider ?? '');
  const [implementationType, setImplementationType] = useState<ImplementationOption>(
    record && isImplementationOption(record.implementationType)
      ? record.implementationType
      : 'sdkwork-native',
  );
  const [visibility, setVisibility] = useState<VisibilityOption>(
    record && isVisibilityOption(record.visibility) ? record.visibility : 'tenant',
  );
  const [installStatus, setInstallStatus] = useState<string>(
    record?.installStatus ?? 'available',
  );
  const [manifest, setManifest] = useState(
    record ? JSON.stringify(record.manifest, null, 2) : '{}',
  );
  const [tags, setTags] = useState(record?.tags.join(', ') ?? '');
  const [allowedRoleCodes, setAllowedRoleCodes] = useState<string[]>(
    record?.allowedRoleCodes ?? [],
  );
  const [source, setSource] = useState<PluginArtifactSource | null>(
    record?.source ?? null,
  );
  /**
   * Catalog image draft. The cover and featured hero persist on the plugin
   * record, while the gallery goes to the curated metadata of a catalog row
   * and to `manifest.catalogMedia` of a locally authored plugin — one draft
   * object either way until the form is saved.
   */
  const [images, setImages] = useState<PluginImageDraft>(() => {
    if (!record) {
      return { iconUrl: '', featuredImageUrl: '', screenshots: [] };
    }
    const manifestMedia = readPluginManifestMedia(record.manifest);
    return {
      iconUrl: record.iconUrl || manifestMedia.cover,
      featuredImageUrl: record.featuredImageUrl ?? '',
      screenshots: readPluginCatalogMedia(record).screenshots,
    };
  });
  /** Unedited image draft; used to avoid rewriting a manifest the operator did not touch. */
  const [initialImages] = useState<PluginImageDraft | null>(() => {
    if (!record) {
      return null;
    }
    const manifestMedia = readPluginManifestMedia(record.manifest);
    return {
      iconUrl: record.iconUrl || manifestMedia.cover,
      featuredImageUrl: record.featuredImageUrl ?? '',
      screenshots: readPluginCatalogMedia(record).screenshots,
    };
  });
  const [imagesUploading, setImagesUploading] = useState(false);
  /** Built once per drawer: the service memoizes Drive preview reads. */
  const imageUploadService = useMemo(() => createPluginCatalogImageUploadService(), []);
  const [submitting, setSubmitting] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    // A save that races an in-flight upload would persist the previous image
    // set, so the drawer waits for the field to settle (the button mirrors it).
    if (imagesUploading) return;
    const parsedManifest = parseManifest(manifest, copy);
    if (typeof parsedManifest === 'string') {
      setFormError(parsedManifest);
      return;
    }
    if (props.mode === 'create' && !source) {
      setFormError(copy.pluginForm.sourceRequired);
      return;
    }
    if (isEdit && !(INSTALL_STATUS_OPTIONS as readonly string[]).includes(installStatus)) {
      setFormError(copy.errors.installStatusInvalid);
      return;
    }
    const galleryChanged = record !== null && screenshotsChanged(record, images.screenshots);
    const imagesDirty = initialImages !== null && (
      images.iconUrl !== initialImages.iconUrl
      || images.featuredImageUrl !== initialImages.featuredImageUrl
      || images.screenshots.length !== initialImages.screenshots.length
      || images.screenshots.some((uri, index) => uri !== initialImages.screenshots[index])
    );
    /**
     * Gallery write target: a curated record merges into its marketplace
     * metadata, while a locally authored plugin keeps `manifest.catalogMedia`.
     * The operator's manifest draft is the merge base in both cases.
     */
    const mediaWrite = record && imagesDirty
      ? writePluginCatalogMedia(
          record,
          { cover: images.iconUrl, screenshots: images.screenshots },
          parsedManifest,
        )
      : null;
    setSubmitting(true);
    setFormError(null);
    // The update contract reads an empty string as "clear the stored value"
    // and an omitted/null field as "leave unchanged"; the create contract
    // stores whatever it receives, so an unset image is simply omitted.
    const iconUrl = trim(images.iconUrl);
    const featuredImageUrl = trim(images.featuredImageUrl);
    // The public featured hero is an `<img src>`; a Drive identity must not be
    // written there because the storefront cannot resolve it.
    const publicFeaturedImageUrl = isDirectImageUrl(featuredImageUrl) ? featuredImageUrl : '';
    const imageFields = mediaWrite
      ? { iconUrl: mediaWrite.iconUrl, featuredImageUrl: publicFeaturedImageUrl }
      : {
          // An untouched Drive identity is not a public `<img src>`; leaving it
          // out keeps the update contract at "leave the stored column alone".
          ...(isDirectImageUrl(iconUrl) ? { iconUrl } : {}),
          ...(isDirectImageUrl(featuredImageUrl) ? { featuredImageUrl } : {}),
        };
    const common = {
      name: trim(name),
      description: isBlank(description) ? undefined : trim(description),
      categoryCode: isBlank(categoryCode) ? undefined : trim(categoryCode),
      versionLabel: trim(versionLabel),
      provider: isBlank(provider) ? undefined : trim(provider),
      visibility,
      tags: parseTags(tags),
      allowedRoleCodes,
      manifest: mediaWrite ? mediaWrite.manifest : parsedManifest,
      ...imageFields,
      // Only a changed gallery rewrites the curated metadata; an untouched
      // projection is left byte-for-byte alone.
      ...(mediaWrite?.marketplaceMetadata && galleryChanged
        ? { marketplaceMetadata: mediaWrite.marketplaceMetadata }
        : {}),
      ...(source ? { source } : {}),
    };
    const action =
      props.mode === 'create'
        ? props.onSubmit({
            pluginKey: trim(pluginKey),
            implementationType,
            ...common,
          })
        : props.onSubmit({
            ...common,
            installStatus: installStatus as Parameters<typeof updatePlugin>[1]['installStatus'],
          });
    void action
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
        isEdit && record
          ? copy.pluginForm.editTitle(record.name)
          : copy.pluginForm.createTitle
      }
      description={
        isEdit && record
          ? copy.pluginForm.editSubtitle(record.pluginKey, copy.labels.status[record.status])
          : undefined
      }
      onClose={() => {
        if (!submitting) props.onClose();
      }}
      footer={
        <div className="flex items-center justify-end gap-2">
          <button
            type="button"
            className={SECONDARY_BUTTON_CLASS}
            onClick={props.onClose}
            disabled={submitting}
          >
            {copy.pluginForm.cancel}
          </button>
          <button
            type="submit"
            form={formId}
            className={PRIMARY_BUTTON_CLASS}
            disabled={submitting || imagesUploading || (props.mode === 'create' && !source)}
          >
            {isEdit ? copy.pluginForm.save : copy.pluginForm.create}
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
        {!isEdit ? (
          <Field label={copy.pluginForm.fields.pluginKey}>
            <input
              className={INPUT_CLASS}
              value={pluginKey}
              onChange={(event) => setPluginKey(event.target.value)}
              placeholder={copy.pluginForm.placeholders.pluginKey}
              required
            />
          </Field>
        ) : null}
        <Field label={copy.pluginForm.fields.name}>
          <input
            className={INPUT_CLASS}
            value={name}
            onChange={(event) => setName(event.target.value)}
            required
          />
        </Field>
        {/* A description runs to several lines, so it keeps the full width. */}
        <Field label={copy.pluginForm.fields.description} layout="stacked">
          <textarea
            className={`${INPUT_CLASS} min-h-20`}
            value={description}
            onChange={(event) => setDescription(event.target.value)}
            rows={3}
          />
        </Field>
        <CategorySelect
          categories={props.categories}
          value={categoryCode}
          onChange={setCategoryCode}
          disabled={submitting}
        />
        {/* One field per row: the label column is what aligns the form, and a
            two-column split breaks that alignment on the second field. */}
        <div className="grid gap-4">
          <Field label={copy.pluginForm.fields.versionLabel}>
            <input
              className={INPUT_CLASS}
              value={versionLabel}
              onChange={(event) => setVersionLabel(event.target.value)}
            />
          </Field>
          {isEdit ? (
            <Field label={copy.pluginForm.fields.installStatus}>
              <select
                className={INPUT_CLASS}
                value={installStatus}
                onChange={(event) => setInstallStatus(event.target.value)}
              >
                {INSTALL_STATUS_OPTIONS.map((option) => (
                  <option key={option} value={option}>
                    {copy.labels.installStatus[option]}
                  </option>
                ))}
              </select>
            </Field>
          ) : (
            <Field label={copy.pluginForm.fields.implementation}>
              <select
                className={INPUT_CLASS}
                value={implementationType}
                onChange={(event) => {
                  const next = event.target.value;
                  if (isImplementationOption(next)) setImplementationType(next);
                }}
              >
                {IMPLEMENTATION_OPTIONS.map((option) => (
                  <option key={option} value={option}>
                    {option}
                  </option>
                ))}
              </select>
            </Field>
          )}
        </div>
        <div className="grid gap-4">
          <Field label={copy.pluginForm.fields.visibility}>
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
          <Field label={copy.pluginForm.fields.provider}>
            <input
              className={INPUT_CLASS}
              value={provider}
              onChange={(event) => setProvider(event.target.value)}
            />
          </Field>
        </div>
        <Field label={copy.pluginForm.fields.tags}>
          <input
            className={INPUT_CLASS}
            value={tags}
            onChange={(event) => setTags(event.target.value)}
          />
        </Field>
        <RoleMultiSelect
          value={allowedRoleCodes}
          onChange={setAllowedRoleCodes}
          roles={props.assignableRoles}
          disabled={submitting}
        />
        <ArtifactSourceField
          driveClient={getPluginsAdminDriveSdkClient()}
          value={source}
          onChange={setSource}
          disabled={submitting}
        />
        <PluginImageFields
          value={images}
          onChange={setImages}
          service={imageUploadService}
          appResourceId={isEdit && record ? record.id : null}
          disabled={submitting}
          onUploadingChange={setImagesUploading}
        />
        {/* A JSON manifest is edited in place, so it keeps the full width. */}
        <Field label={copy.pluginForm.fields.manifest} layout="stacked">
          <textarea
            className={`${INPUT_CLASS} font-mono text-xs`}
            value={manifest}
            onChange={(event) => setManifest(event.target.value)}
            rows={5}
          />
        </Field>
      </form>
    </SurfaceDrawer>
  );
}

/**
 * Plugin category registry (`/backend/v3/api/plugin_categories`).
 *
 * The list pages on the server and owns the whole category lifecycle: create,
 * edit, enable/disable, reorder and soft delete. Reordering goes through the
 * server-side move command because the registry order is global — the page only
 * ever knows its own window, so the backend swaps a category with its
 * neighbour and renumbers the whole registry.
 */
export function PluginCategoriesPage() {
  const copy = usePluginsAdminCopy();
  const locale = usePluginsAdminLocale();
  const [records, setRecords] = useState<PluginCategoryRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [editor, setEditor] = useState<CategoryEditorState | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<PluginCategoryRecord | null>(null);
  const [reloadToken, setReloadToken] = useState(0);
  const [keyword, setKeyword] = useState('');
  /** Debounced keyword; typing must not fire one list request per keystroke. */
  const [appliedKeyword, setAppliedKeyword] = useState('');
  const [lifecycleFilter, setLifecycleFilter] = useState('');
  const [bulkTarget, setBulkTarget] = useState<'active' | 'disabled' | null>(null);
  /** 1-based page requested from the category endpoint. */
  const [page, setPage] = useState(1);
  /** Rows requested per page; the bar offers the shared size options. */
  const [pageSize, setPageSize] = useState(DEFAULT_ADMIN_LIST_PAGE_SIZE);
  /** Rows in the registry across every page (`pageInfo.totalItems`). */
  const [totalItems, setTotalItems] = useState(0);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      setAppliedKeyword(keyword);
      setPage(1);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [keyword]);

  const reload = useCallback(() => {
    setReloadToken((token) => token + 1);
  }, []);

  /** True when the search box narrows the list, so the empty state can say so. */
  const filtersActive = appliedKeyword.trim().length > 0 || lifecycleFilter.length > 0;

  const clearFilters = useCallback(() => {
    setKeyword('');
    setAppliedKeyword('');
    setLifecycleFilter('');
    setPage(1);
  }, []);

  useEffect(() => {
    let active = true;
    setLoading(true);
    listPluginCategories({
      page,
      pageSize,
      ...(appliedKeyword.trim().length > 0 ? { q: appliedKeyword } : {}),
      ...(lifecycleFilter.length > 0
        ? {
            lifecycleStatus: lifecycleFilter as NonNullable<
              Parameters<typeof listPluginCategories>[0]
            >['lifecycleStatus'],
          }
        : {}),
    })
      .then((categoryPage) => {
        if (!active) return;
        const total = pageInfoTotalItems(categoryPage.pageInfo);
        setRecords(categoryPage.items);
        setTotalItems(total);
        setError(null);
        // A deletion or a narrowed query can leave the current page past the
        // end of the result set: fall back to the last populated page. The
        // clamp targets a page the response already covers, so the follow-up
        // load is in range and cannot loop.
        const lastPage = lastPageFor(total, pageSize);
        if (page > lastPage) {
          setPage(lastPage);
        }
      })
      .catch((cause: unknown) => {
        if (!active) return;
        setError(errorMessage(cause));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [reloadToken, page, pageSize, appliedKeyword, lifecycleFilter]);

  /**
   * A different page size renumbers every row, so the list restarts at page 1.
   */
  const changePageSize = (next: number) => {
    setPageSize(next);
    setPage(1);
  };

  const runAction = useCallback(
    async (action: () => Promise<unknown>, successNotice: string): Promise<boolean> => {
      setError(null);
      setNotice(null);
      setSaving(true);
      try {
        await action();
        setNotice(successNotice);
        reload();
        return true;
      } catch (cause: unknown) {
        setError(errorMessage(cause));
        return false;
      } finally {
        setSaving(false);
      }
    },
    [reload],
  );

  const toggleLifecycle = (record: PluginCategoryRecord) => {
    const nextStatus = record.lifecycleStatus === 'active' ? 'disabled' : 'active';
    void runAction(
      () => updatePluginCategory(record.categoryCode, { lifecycleStatus: nextStatus }),
      copy.categories.notices.statusChanged(record.name, copy.labels.status[nextStatus]),
    );
  };

  const moveCategory = (record: PluginCategoryRecord, direction: 'up' | 'down') => {
    void runAction(
      () => movePluginCategory(record.categoryCode, direction),
      copy.categories.notices.moved(record.name),
    );
  };

  /** Tenant-wide bulk category flip in one backend statement. */
  const confirmBulkStatus = () => {
    if (!bulkTarget) return;
    const target = bulkTarget;
    void (async () => {
      setSaving(true);
      setError(null);
      setNotice(null);
      try {
        const result = await setPluginCategoriesStatus({ lifecycleStatus: target });
        setNotice(copy.categories.bulk.done(result.updated_count, copy.labels.status[target]));
        setBulkTarget(null);
        setPage(1);
        reload();
      } catch (cause: unknown) {
        setError(errorMessage(cause));
      } finally {
        setSaving(false);
      }
    })();
  };

  const confirmDelete = () => {
    if (!deleteTarget) return;
    const target = deleteTarget;
    void runAction(
      () => deletePluginCategory(target.categoryCode),
      copy.categories.notices.deleted(target.name),
    ).then((succeeded) => {
      if (succeeded) setDeleteTarget(null);
    });
  };

  /** Rows before the current page; the move bounds are registry-wide. */
  const pageOffset = (page - 1) * pageSize;

  return (
    <section className="embedded-fill-page">
      <header className="admin-page-header">
        <div>
          <h1 className="admin-page-header__title">{copy.categories.title}</h1>
          <p className="admin-page-header__description">{copy.categories.description}</p>
        </div>
        <div className="admin-page-header__actions">
          <button
            type="button"
            className={SECONDARY_BUTTON_CLASS}
            disabled={saving}
            onClick={() => setBulkTarget('active')}
          >
            {copy.categories.bulk.enableAll}
          </button>
          <button
            type="button"
            className={SECONDARY_BUTTON_CLASS}
            disabled={saving}
            onClick={() => setBulkTarget('disabled')}
          >
            {copy.categories.bulk.disableAll}
          </button>
          <button
            type="button"
            className={PRIMARY_BUTTON_CLASS}
            disabled={saving}
            onClick={() => setEditor({ mode: 'create' })}
          >
            {copy.categories.newCategory}
          </button>
        </div>
      </header>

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
        <div className="admin-list-toolbar">
          <div className="admin-list-toolbar__filters">
            <label className="admin-field admin-field--search">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.filterLabel}</span>
              <input
                className={INPUT_CLASS}
                value={keyword}
                onChange={(event) => setKeyword(event.target.value)}
                placeholder={copy.categories.filterPlaceholder}
              />
            </label>
            <label className="admin-field admin-field--compact">
              <span className={LABEL_TEXT_CLASS}>{copy.categories.lifecycleLabel}</span>
              <select
                className={INPUT_CLASS}
                value={lifecycleFilter}
                onChange={(event) => {
                  setLifecycleFilter(event.target.value);
                  setPage(1);
                }}
              >
                <option value="">{copy.categories.allLifecycles}</option>
                {LIFECYCLE_FILTER_OPTIONS.map((status) => (
                  <option key={status} value={status}>
                    {copy.labels.status[status]}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <div className="admin-list-toolbar__actions">
            <button
              type="button"
              className={SECONDARY_BUTTON_CLASS}
              onClick={reload}
              disabled={loading || saving}
            >
              {copy.categories.refresh}
            </button>
          </div>
        </div>

        <div className="table-frame">
          {records.length === 0 ? (
            <div className="admin-list-state">
              <span>
                {loading
                  ? copy.categories.loading
                  : filtersActive
                    ? copy.categories.emptyFiltered
                    : copy.categories.empty}
              </span>
              {!loading && filtersActive ? (
                <button type="button" className={SECONDARY_BUTTON_CLASS} onClick={clearFilters}>
                  {copy.categories.clearFilters}
                </button>
              ) : null}
            </div>
          ) : (
            <table className="admin-list-table">
              <thead>
                <tr>
                  <th>{copy.categories.table.category}</th>
                  <th>{copy.categories.table.code}</th>
                  <th>{copy.categories.table.sortOrder}</th>
                  <th>{copy.categories.table.status}</th>
                  <th>{copy.categories.table.updated}</th>
                  <th className="text-right">{copy.categories.table.actions}</th>
                </tr>
              </thead>
              <tbody>
                {records.map((record, index) => {
                  const registryIndex = pageOffset + index;
                  const isFirst = registryIndex === 0;
                  const isLastRowOfPage = index === records.length - 1;
                  const isLast = isLastRowOfPage && pageOffset + records.length >= totalItems;
                  const isActive = record.lifecycleStatus === 'active';
                  return (
                    <tr key={record.id}>
                      <td>
                        <span className="admin-list-table__primary">{record.name}</span>
                        {record.description ? (
                          <span className="admin-list-table__secondary">{record.description}</span>
                        ) : null}
                      </td>
                      <td>
                        <code className="font-mono text-xs">{record.categoryCode}</code>
                      </td>
                      <td className="tabular-nums">{record.sortOrder}</td>
                      <td>
                        <Badge tone={statusTone(record.lifecycleStatus)}>
                          {copy.labels.status[record.lifecycleStatus]}
                        </Badge>
                      </td>
                      <td className="text-xs" title={record.updatedAt}>
                        {formatTimestamp(record.updatedAt, locale)}
                      </td>
                      <td>
                        <div className="flex flex-wrap justify-end gap-2">
                          <button
                            type="button"
                            className={SECONDARY_BUTTON_CLASS}
                            disabled={saving}
                            onClick={() => setEditor({ mode: 'edit', record })}
                          >
                            {copy.categories.actions.edit}
                          </button>
                          <button
                            type="button"
                            className={SECONDARY_BUTTON_CLASS}
                            disabled={saving}
                            onClick={() => toggleLifecycle(record)}
                          >
                            {isActive
                              ? copy.categories.actions.disable
                              : copy.categories.actions.enable}
                          </button>
                          <button
                            type="button"
                            className={SECONDARY_BUTTON_CLASS}
                            aria-label={copy.categories.actions.moveUp}
                            title={copy.categories.actions.moveUp}
                            disabled={saving || isFirst}
                            onClick={() => moveCategory(record, 'up')}
                          >
                            ↑
                          </button>
                          <button
                            type="button"
                            className={SECONDARY_BUTTON_CLASS}
                            aria-label={copy.categories.actions.moveDown}
                            title={copy.categories.actions.moveDown}
                            disabled={saving || isLast}
                            onClick={() => moveCategory(record, 'down')}
                          >
                            ↓
                          </button>
                          <button
                            type="button"
                            className={DANGER_BUTTON_CLASS}
                            disabled={saving}
                            onClick={() => setDeleteTarget(record)}
                          >
                            {copy.categories.actions.delete}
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
        {records.length > 0 ? (
          <AdminListPagination
            page={page}
            pageSize={pageSize}
            itemCount={records.length}
            totalItems={totalItems}
            hasNextPage={page * pageSize < totalItems}
            copy={copy.pagination}
            disabled={loading || saving}
            onPageChange={setPage}
            onPageSizeChange={changePageSize}
          />
        ) : null}
      </div>

      {editor?.mode === 'create' ? (
        <CategoryEditorDrawer
          mode="create"
          onClose={() => setEditor(null)}
          onSubmit={async (body) => {
            const succeeded = await runAction(
              () => createPluginCategory(body),
              copy.categories.notices.created(body.name),
            );
            if (succeeded) {
              setEditor(null);
            }
          }}
        />
      ) : null}
      {editor?.mode === 'edit' ? (
        <CategoryEditorDrawer
          mode="edit"
          record={editor.record}
          onClose={() => setEditor(null)}
          onSubmit={async (body) => {
            const succeeded = await runAction(
              () => updatePluginCategory(editor.record.categoryCode, body),
              copy.categories.notices.updated(editor.record.name),
            );
            if (succeeded) {
              setEditor(null);
            }
          }}
        />
      ) : null}

      <ConfirmModal
        open={deleteTarget !== null}
        title={copy.categories.actions.delete}
        description={
          deleteTarget ? copy.categories.confirmDelete(deleteTarget.name, deleteTarget.categoryCode) : ''
        }
        confirmLabel={copy.categories.actions.delete}
        cancelLabel={copy.categoryForm.cancel}
        busy={saving}
        onConfirm={confirmDelete}
        onCancel={() => setDeleteTarget(null)}
      />

      <ConfirmModal
        open={bulkTarget !== null}
        title={
          bulkTarget === 'active'
            ? copy.categories.bulk.enableAllTitle
            : copy.categories.bulk.disableAllTitle
        }
        description={
          bulkTarget === 'active'
            ? copy.categories.bulk.enableAllDescription
            : copy.categories.bulk.disableAllDescription
        }
        confirmLabel={
          bulkTarget === 'active' ? copy.categories.bulk.enableAll : copy.categories.bulk.disableAll
        }
        cancelLabel={copy.categoryForm.cancel}
        busy={saving}
        tone="default"
        onConfirm={confirmBulkStatus}
        onCancel={() => setBulkTarget(null)}
      />
    </section>
  );
}

type CategoryEditorState =
  | { mode: 'create' }
  | { mode: 'edit'; record: PluginCategoryRecord };

type CategoryEditorDrawerProps =
  | {
      mode: 'create';
      onClose: () => void;
      onSubmit: (body: CreatePluginCategoryCommand) => Promise<unknown>;
    }
  | {
      mode: 'edit';
      record: PluginCategoryRecord;
      onClose: () => void;
      onSubmit: (body: UpdatePluginCategoryCommand) => Promise<unknown>;
    };

const CATEGORY_CODE_PATTERN = /^[a-z0-9][a-z0-9_-]{1,127}$/;
const INTEGER_PATTERN = /^-?\d+$/;

/**
 * Create/edit drawer for one taxonomy node.
 *
 * The category code is the registry identity: it is only editable while the
 * node is being created, and every other field — including the registry
 * position — is edited in place. Status changes live on the list row so the
 * operator can enable or disable a category without opening the form.
 */
function CategoryEditorDrawer(props: CategoryEditorDrawerProps) {
  const copy = usePluginsAdminCopy();
  const isEdit = props.mode === 'edit';
  const record = isEdit ? props.record : null;
  const formId = useId();
  const [categoryCode, setCategoryCode] = useState(record?.categoryCode ?? '');
  const [name, setName] = useState(record?.name ?? '');
  const [description, setDescription] = useState(record?.description ?? '');
  const [sortOrder, setSortOrder] = useState(record ? String(record.sortOrder) : '');
  const [submitting, setSubmitting] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    const normalizedCode = trim(categoryCode);
    if (!isEdit && !CATEGORY_CODE_PATTERN.test(normalizedCode)) {
      setFormError(copy.errors.categoryCodeInvalid);
      return;
    }
    const normalizedSortOrder = trim(sortOrder);
    let parsedSortOrder: number | undefined;
    if (normalizedSortOrder.length > 0) {
      if (!INTEGER_PATTERN.test(normalizedSortOrder)) {
        setFormError(copy.errors.sortOrderInvalid);
        return;
      }
      parsedSortOrder = Number.parseInt(normalizedSortOrder, 10);
      if (!Number.isFinite(parsedSortOrder)) {
        setFormError(copy.errors.sortOrderInvalid);
        return;
      }
    }
    setSubmitting(true);
    setFormError(null);
    const action = isEdit
      ? props.onSubmit({
          name: trim(name),
          // An empty value clears the description; omitting the field keeps it.
          description: trim(description),
          ...(parsedSortOrder === undefined ? {} : { sortOrder: parsedSortOrder }),
        })
      : props.onSubmit({
          categoryCode: normalizedCode,
          name: trim(name),
          ...(isBlank(description) ? {} : { description: trim(description) }),
          ...(parsedSortOrder === undefined ? {} : { sortOrder: parsedSortOrder }),
        });
    void action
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
        isEdit && record
          ? copy.categoryForm.editTitle(record.name)
          : copy.categoryForm.createTitle
      }
      description={
        isEdit && record
          ? copy.categoryForm.editSubtitle(
              record.categoryCode,
              copy.labels.status[record.lifecycleStatus],
            )
          : copy.categoryForm.createSubtitle
      }
      onClose={() => {
        if (!submitting) props.onClose();
      }}
      footer={
        <div className="flex items-center justify-end gap-2">
          <button
            type="button"
            className={SECONDARY_BUTTON_CLASS}
            onClick={props.onClose}
            disabled={submitting}
          >
            {copy.categoryForm.cancel}
          </button>
          <button type="submit" form={formId} className={PRIMARY_BUTTON_CLASS} disabled={submitting}>
            {isEdit ? copy.categoryForm.save : copy.categoryForm.create}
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
        {isEdit && record ? (
          <Field label={copy.categoryForm.fields.categoryCode}>
            <input className={INPUT_CLASS} value={record.categoryCode} readOnly />
            <span className="text-xs">{copy.categoryForm.codeImmutable}</span>
          </Field>
        ) : (
          <Field label={copy.categoryForm.fields.categoryCode}>
            <input
              className={INPUT_CLASS}
              value={categoryCode}
              onChange={(event) => setCategoryCode(event.target.value)}
              placeholder={copy.categoryForm.placeholders.categoryCode}
              pattern="[a-z0-9][a-z0-9_-]{1,127}"
              required
            />
          </Field>
        )}
        <Field label={copy.categoryForm.fields.name}>
          <input
            className={INPUT_CLASS}
            value={name}
            onChange={(event) => setName(event.target.value)}
            required
          />
        </Field>
        <Field label={copy.categoryForm.fields.description}>
          <textarea
            className={`${INPUT_CLASS} min-h-20`}
            value={description}
            onChange={(event) => setDescription(event.target.value)}
            rows={3}
          />
        </Field>
        <Field label={copy.categoryForm.fields.sortOrder}>
          <input
            className={INPUT_CLASS}
            value={sortOrder}
            onChange={(event) => setSortOrder(event.target.value)}
            placeholder={copy.categoryForm.placeholders.sortOrder}
            inputMode="numeric"
          />
          <span className="text-xs">{copy.categoryForm.sortOrderHint}</span>
        </Field>
      </form>
    </SurfaceDrawer>
  );
}

export {
  PLUGINS_ADMIN_COPY,
  resolvePluginsAdminCopy,
  usePluginsAdminCopy,
  usePluginsAdminLocale,
  type PluginsAdminCopy,
} from './copy/pluginsAdminCopy.ts';

export { PluginsFeaturedPage };

export type { PluginsFeaturedPageProps } from './pages/PluginsFeaturedPage.tsx';
