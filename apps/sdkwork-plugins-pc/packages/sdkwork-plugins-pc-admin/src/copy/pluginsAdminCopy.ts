import { useEffect, useState } from 'react';

/**
 * Local copy bundle for the managed plugin and plugin category administration
 * blocks.
 *
 * The block is mounted by several hosts, so it carries its own English and
 * Chinese copy instead of depending on host-specific translation keys. The
 * language is read from the host document language (`<html lang>`), which both
 * the Cloud Router admin shell and the Plugins shell keep in sync with their
 * i18n instance.
 */
const en = {
  overlay: {
    close: 'Close',
  },
  selection: {
    searchPlaceholder: 'Search…',
    noMatch: 'No matching options.',
    selectedCount: (count: number) => `${count} selected`,
    clear: 'Clear selection',
    cancel: 'Cancel',
    confirm: 'Apply',
  },
  roles: {
    legend: 'Visible to roles',
    allRoles: 'All roles (default)',
    customRole: 'Custom role',
    modalTitle: 'Select visible roles',
    modalDescription:
      'The plugin is visible to every selected role. Leave the selection empty to keep it visible to all roles.',
    labels: {} as Record<string, string>,
  },
  artifactSource: {
    legend: 'Artifact source',
    hint: 'Choose how the plugin package content is provided.',
    mode: {
      driveFile: 'Upload archive',
      driveDirectory: 'Drive directory',
      git: 'Git repository',
    },
    driveFile: {
      archive: 'Package archive',
      chooseHint:
        'Upload a .zip, .tar, .gz, .tgz or .skillpkg archive through sdkwork-drive.',
      upload: 'Upload archive',
      uploading: 'Uploading…',
      uploaded: (name: string) => `Uploaded: ${name}`,
      missingFile: 'Select a package archive to upload through sdkwork-drive.',
      ref: 'Drive artifact',
    },
    driveDirectory: {
      choose: 'Select a directory',
      placeholder: 'Select a sdkwork-drive directory',
      selected: (path: string) => `Selected: ${path}`,
      pickerTitle: 'Select a sdkwork-drive directory',
      pickerDescription: 'Pick the directory that contains the plugin package.',
      space: 'Drive space',
      root: 'Root',
      empty: 'No folders in this directory.',
      noSpaces: 'No sdkwork-drive spaces are available.',
      loading: 'Loading directories…',
      error: 'Unable to load sdkwork-drive directories.',
      selectCurrent: 'Select this directory',
      selectRootHint: 'Open a folder before selecting it.',
      cancel: 'Cancel',
      confirm: 'Select directory',
    },
    git: {
      repositoryUrl: 'Git repository URL',
      repositoryUrlPlaceholder: 'https://github.com/org/repo.git',
      repositoryPath: 'Path in repository',
      repositoryPathPlaceholder: 'plugins/my-plugin',
      gitRef: 'Branch, tag, or commit',
      gitRefPlaceholder: 'main (optional)',
      hint: 'Only https clone URLs are supported. The path is relative to the repository root; use . for the root.',
      invalidUrl: 'Enter a full https Git repository URL.',
      invalidPath: 'Enter a relative repository path (no leading / or ..).',
      invalidRef: 'Use a branch, tag, or commit id without spaces or ..',
    },
  },
  plugins: {
    title: 'Plugin Management',
    description: 'Managed plugins served through the backend administration API.',
    sections: {
      label: 'Plugin management views',
      catalog: 'Catalog',
      featured: 'Featured curation',
    },
    newPlugin: 'New plugin',
    refresh: 'Refresh',
    loading: 'Loading plugins…',
    empty: 'No managed plugins yet',
    emptyFiltered: 'No plugins match the current filters',
    clearFilters: 'Clear filters',
    total: (count: number) => `${count} ${count === 1 ? 'plugin' : 'plugins'}`,
    filterLabel: 'Filter by keyword',
    filterPlaceholder: 'name, key, tag, provider',
    filters: {
      categoryLabel: 'Category',
      allCategories: 'All categories',
      lifecycleLabel: 'Status',
      allLifecycles: 'All statuses',
    },
    bulk: {
      enableAll: 'Enable all',
      disableAll: 'Disable all',
      enableAllTitle: 'Enable all disabled plugins?',
      disableAllTitle: 'Disable all active plugins?',
      enableAllDescription: (scope: string) =>
        `Every disabled plugin ${scope} becomes active and returns to the marketplace. Drafts and archived plugins are untouched.`,
      disableAllDescription: (scope: string) =>
        `Every active plugin ${scope} becomes disabled and disappears from the marketplace. Drafts and archived plugins are untouched.`,
      scopeAll: 'in this tenant',
      scopeCategory: (code: string) => `in category ${code}`,
      done: (count: number, target: string) => `${count} plugin(s) are now ${target}`,
    },
    table: {
      plugin: 'Plugin',
      category: 'Category',
      implementation: 'Implementation',
      visibility: 'Visibility',
      roles: 'Roles',
      status: 'Status',
      install: 'Install',
      version: 'Version',
      updated: 'Updated',
      actions: 'Actions',
    },
    visibilityPolicy: {
      title: 'Role-based visibility',
      toggle: 'Restrict visible plugins by role',
      stateOn: 'On',
      stateOff: 'Off',
      off: 'Off — every signed-in user sees the same published catalog.',
      on: 'On — a plugin with visible roles is shown only to users holding one of them; a plugin without roles stays open to everyone.',
      loading: 'Loading visibility policy…',
      saving: 'Saving…',
    },
    actions: {
      edit: 'Edit',
      delete: 'Delete',
      more: 'More actions',
    },
    transitions: {
      activate: 'Activate',
      disable: 'Disable',
      archive: 'Archive',
    },
    confirmDelete: (name: string, pluginKey: string) =>
      `Delete plugin ${name} (${pluginKey})? The record is soft-deleted and leaves the catalog.`,
    notices: {
      created: 'Plugin created',
      updated: (name: string) => `Plugin ${name} updated`,
      deleted: (name: string) => `Plugin ${name} deleted`,
      statusChanged: (name: string, status: string) => `Plugin ${name} is now ${status}`,
    },
  },
  pluginForm: {
    fields: {
      pluginKey: 'Plugin key',
      name: 'Name',
      description: 'Description',
      category: 'Category',
      versionLabel: 'Version label',
      implementation: 'Implementation',
      visibility: 'Visibility',
      installStatus: 'Install status',
      provider: 'Provider',
      tags: 'Tags (comma separated)',
      manifest: 'Manifest (JSON object)',
      cover: 'Cover image',
      featuredImage: 'Featured cover',
      screenshots: 'Screenshots',
    },
    placeholders: {
      pluginKey: 'web-search',
    },
    uncategorized: 'Uncategorized',
    categoryPickerTitle: 'Select plugin category',
    categoryPickerDescription:
      'Choose the marketplace category this plugin is filed under.',
    cancel: 'Cancel',
    createTitle: 'Create plugin',
    create: 'Create',
    editTitle: (name: string) => `Edit plugin ${name}`,
    editSubtitle: (pluginKey: string, status: string) => `${pluginKey} · status ${status}`,
    save: 'Save',
    sourceRequired: 'Select an artifact source before creating the plugin.',
    images: {
      coverHint: 'Shown on catalog cards and the management list. One image up to 5 MiB.',
      featuredHint: 'Optional hero image used by the featured placement card.',
      screenshotsHint: (max: number) => `Up to ${max} images, shown in this order.`,
      screenshotsBadge: (count: number) =>
        `${count} ${count === 1 ? 'screenshot' : 'screenshots'}`,
      createHint:
        'Save the plugin first, then upload its catalog images from the edit drawer.',
      upload: {
        pickImage: 'Upload image',
        replaceImage: 'Replace image',
        removeImage: 'Remove image',
        retryUpload: 'Retry upload',
        uploading: 'Uploading…',
        uploadFailed: 'Upload failed',
        invalidFileType: 'Only image files are supported.',
        fileTooLarge: 'This image is too large.',
        fileTooLargeDetail: 'Images must be {max} or smaller.',
        emptyFile: 'This file is empty.',
        tooManyFiles: 'Too many images selected.',
        previewUnavailable: 'Preview unavailable',
        chooseFromAlbum: 'Choose from album',
        takePhoto: 'Take photo',
        cancel: 'Cancel',
      },
    },
  },
  categories: {
    title: 'Plugin Categories',
    description: 'Marketplace category registry served through the backend administration API.',
    newCategory: 'New category',
    refresh: 'Refresh',
    loading: 'Loading categories…',
    empty: 'No plugin categories yet',
    emptyFiltered: 'No categories match the current filters',
    clearFilters: 'Clear filters',
    total: (count: number) => `${count} ${count === 1 ? 'category' : 'categories'}`,
    filterLabel: 'Filter by keyword',
    filterPlaceholder: 'name, code, description',
    lifecycleLabel: 'Status',
    allLifecycles: 'All statuses',
    table: {
      category: 'Category',
      code: 'Code',
      sortOrder: 'Sort order',
      status: 'Status',
      updated: 'Updated',
      actions: 'Actions',
    },
    actions: {
      edit: 'Edit',
      delete: 'Delete',
      enable: 'Enable',
      disable: 'Disable',
      moveUp: 'Move up',
      moveDown: 'Move down',
    },
    confirmDelete: (name: string, categoryCode: string) =>
      `Delete category ${name} (${categoryCode})? The record is soft-deleted and leaves the registry. A category that plugins still reference cannot be deleted.`,
    bulk: {
      enableAll: 'Enable all',
      disableAll: 'Disable all',
      enableAllTitle: 'Enable all disabled categories?',
      disableAllTitle: 'Disable all active categories?',
      enableAllDescription:
        'Every disabled category of this tenant becomes active and returns to the marketplace. Drafts and archived categories are untouched.',
      disableAllDescription:
        'Every active category of this tenant becomes disabled, and the plugins filed under it disappear from the marketplace until it is enabled again. Drafts and archived categories are untouched.',
      done: (count: number, target: string) =>
        `${count} categor${count === 1 ? 'y is' : 'ies are'} now ${target}`,
    },
    notices: {
      created: (name: string) => `Category ${name} created`,
      updated: (name: string) => `Category ${name} updated`,
      deleted: (name: string) => `Category ${name} deleted`,
      statusChanged: (name: string, status: string) => `Category ${name} is now ${status}`,
      moved: (name: string) => `Category ${name} moved`,
    },
  },
  featured: {
    title: 'Featured Curation',
    description:
      'Curate the single-item and collection placements shown on the plugin marketplace.',
    newShelf: 'New shelf',
    refresh: 'Refresh',
    loading: 'Loading featured shelves…',
    empty: 'No featured shelves yet',
    total: (count: number) => `${count} ${count === 1 ? 'shelf' : 'shelves'}`,
    table: {
      shelf: 'Shelf',
      kind: 'Kind',
      members: 'Members',
      sortOrder: 'Sort order',
      visibility: 'Visibility',
      actions: 'Actions',
    },
    kind: {
      item: 'Single item',
      collection: 'Collection',
    },
    defaultVisibility: 'Public (default)',
    accessHint:
      'The catalog read does not report the stored visibility or role grants, so this is the platform default. Saving the shelf writes the values chosen in the editor.',
    actions: {
      edit: 'Edit',
      delete: 'Delete',
    },
    confirmDelete: (title: string, shelfCode: string) =>
      `Delete featured shelf ${title} (${shelfCode})? Its members are removed with it and the marketplace stops showing it.`,
    notices: {
      created: (title: string) => `Featured shelf ${title} created`,
      updated: (title: string) => `Featured shelf ${title} updated`,
      deleted: (title: string) => `Featured shelf ${title} deleted`,
    },
    form: {
      createTitle: 'Create featured shelf',
      createSubtitle:
        'A single-item shelf holds exactly one plugin; a collection holds at least one.',
      editTitle: (title: string) => `Edit featured shelf ${title}`,
      editSubtitle: (shelfCode: string) => `${shelfCode} · scope plugin`,
      fields: {
        shelfCode: 'Shelf code',
        kind: 'Kind',
        title: 'Title',
        description: 'Description',
        artworkUrl: 'Artwork URL',
        sortOrder: 'Sort order',
        visibility: 'Visibility',
        members: 'Members',
      },
      placeholders: {
        shelfCode: 'editor-picks',
        title: 'Editor picks',
        artworkUrl: 'https://cdn.example.com/featured/editor-picks.png',
        sortOrder: '10',
      },
      codeImmutable:
        'The shelf code is the key the catalog addresses this shelf by and cannot be changed.',
      kindItemHint: 'A single-item shelf keeps one member; choosing another replaces it.',
      kindCollectionHint:
        'A collection keeps at least one member and shows them in the order below.',
      sortOrderHint:
        'Lower values appear first. Leave empty to keep the current position.',
      visibilityHint:
        'Applies to the shelf. The catalog read does not report stored visibility, so saving writes the value selected here.',
      artworkHint: 'Optional cover image shown on the featured card.',
      membersItemHint: 'Select exactly one plugin.',
      membersCollectionHint: 'Select at least one plugin, then order the members below.',
      addSingleMember: 'Choose a member',
      addMember: 'Choose members',
      replaceMember: 'Choose a member',
      noMembers: 'No members selected yet.',
      selectedCount: (count: number) => `${count} selected`,
      memberPickerTitle: 'Select featured plugins',
      memberPickerDescription:
        'Search the plugin catalog and pick the members this shelf shows. The plugin key identifies the member.',
      memberSearchPlaceholder: 'Search plugins by name, key, tag or provider',
      memberPickerEmpty: 'No plugins match the search.',
      memberPickerLoading: 'Loading plugins…',
      memberPickerError: 'Unable to load the plugin catalog.',
      displayName: 'Display name override',
      displayDescription: 'Display description override',
      installWithCollection: 'Install with collection',
      installWithCollectionHint:
        'When enabled, installing the collection also installs this member.',
      removeMember: 'Remove member',
      moveUp: 'Move up',
      moveDown: 'Move down',
      cancel: 'Cancel',
      create: 'Create',
      save: 'Save',
    },
    errors: {
      shelfCodeInvalid:
        'Shelf code must match ^[a-z0-9][a-z0-9_-]{1,127}$ (lowercase letters, digits, hyphen, underscore).',
      titleRequired: 'Enter a shelf title.',
      sortOrderInvalid: 'Sort order must be an integer.',
      itemMemberRequired: 'A single-item shelf must have exactly one member.',
      collectionMemberRequired: 'A collection must have at least one member.',
    },
  },
  categoryForm: {
    fields: {
      categoryCode: 'Category code',
      name: 'Name',
      description: 'Description',
      sortOrder: 'Sort order',
    },
    placeholders: {
      categoryCode: 'search-tools',
      sortOrder: 'Auto (append at the end)',
    },
    createTitle: 'Create category',
    createSubtitle: 'Add a taxonomy node to the marketplace category registry.',
    editTitle: (name: string) => `Edit category ${name}`,
    editSubtitle: (categoryCode: string, status: string) => `${categoryCode} · status ${status}`,
    codeImmutable: 'The category code is the registry key and cannot be changed.',
    sortOrderHint:
      'Position in the registry. Leave empty when creating to append after the last category.',
    cancel: 'Cancel',
    create: 'Create',
    save: 'Save',
  },
  pagination: {
    previous: 'Previous page',
    next: 'Next page',
    pageSize: 'Rows per page',
    page: (page: number, totalPages: number) => `Page ${page} / ${totalPages}`,
    showing: (start: number, end: number, total: number) =>
      `Showing ${start} - ${end} of ${total}`,
  },
  labels: {
    status: {
      draft: 'Draft',
      active: 'Active',
      disabled: 'Disabled',
      archived: 'Archived',
      deleted: 'Deleted',
    },
    visibility: {
      private: 'Private',
      organization: 'Organization',
      tenant: 'Tenant',
      public: 'Public',
    },
    installStatus: {
      available: 'Available',
      installed: 'Installed',
      disabled: 'Disabled',
    },
  },
  errors: {
    manifestNotObject: 'Manifest must be a JSON object',
    manifestNotJson: 'Manifest is not valid JSON',
    installStatusInvalid: 'Install status must be available, installed, or disabled',
    sortOrderInvalid: 'Sort order must be an integer',
    categoryCodeInvalid:
      'Category code must match ^[a-z0-9][a-z0-9_-]{1,127}$ (lowercase letters, digits, hyphen, underscore).',
    runtimeNotConfigured:
      'Plugins admin runtime is not configured: call configurePluginsAdminRuntime({ getBackendSdkClient, getDriveSdkClient }) before rendering PluginsPage',
  },
};

export type PluginsAdminCopy = typeof en;

const zh: PluginsAdminCopy = {
  overlay: {
    close: '关闭',
  },
  selection: {
    searchPlaceholder: '搜索…',
    noMatch: '无匹配项',
    selectedCount: (count) => `已选 ${count} 项`,
    clear: '清空选择',
    cancel: '取消',
    confirm: '确定',
  },
  roles: {
    legend: '可见角色',
    allRoles: '全部角色（默认）',
    customRole: '自定义角色',
    modalTitle: '选择可见角色',
    modalDescription: '插件对所选角色可见；不选择任何角色时，默认对全部角色可见。',
    labels: {
      app_user: '应用用户',
      org_admin: '组织管理员',
      org_assistant: '组织助理',
      org_auditor: '组织审计员',
      org_finance: '组织财务',
      org_operations: '组织运营',
      platform_system_admin: '平台系统管理员',
      platform_super_admin: '平台超级管理员',
      skills_admin_operator: '技能运营管理员',
      skills_marketplace_user: '技能市场用户',
    },
  },
  artifactSource: {
    legend: '产物来源',
    hint: '选择插件包内容的提供方式。',
    mode: {
      driveFile: '本地压缩包',
      driveDirectory: 'Drive 目录',
      git: 'Git 仓库',
    },
    driveFile: {
      archive: '插件包压缩包',
      chooseHint: '通过 sdkwork-drive 上传 .zip、.tar、.gz、.tgz 或 .skillpkg 压缩包。',
      upload: '上传压缩包',
      uploading: '上传中…',
      uploaded: (name) => `已上传：${name}`,
      missingFile: '请选择要通过 sdkwork-drive 上传的插件包压缩包。',
      ref: 'Drive 产物',
    },
    driveDirectory: {
      choose: '选择目录',
      placeholder: '选择 sdkwork-drive 目录',
      selected: (path) => `已选择：${path}`,
      pickerTitle: '选择 sdkwork-drive 目录',
      pickerDescription: '选择包含插件包内容的目录。',
      space: 'Drive 空间',
      root: '根目录',
      empty: '该目录下没有子目录。',
      noSpaces: '没有可用的 sdkwork-drive 空间。',
      loading: '正在加载目录…',
      error: '无法加载 sdkwork-drive 目录。',
      selectCurrent: '选择当前目录',
      selectRootHint: '请先进入一个目录再选择。',
      cancel: '取消',
      confirm: '选择目录',
    },
    git: {
      repositoryUrl: 'Git 仓库地址',
      repositoryUrlPlaceholder: 'https://github.com/org/repo.git',
      repositoryPath: '仓库内路径',
      repositoryPathPlaceholder: 'plugins/my-plugin',
      gitRef: '分支 / 标签 / 提交',
      gitRefPlaceholder: 'main（可选）',
      hint: '仅支持 https 克隆地址；路径相对于仓库根目录，根目录请填写 .。',
      invalidUrl: '请填写完整的 https Git 仓库地址。',
      invalidPath: '请填写相对仓库路径（不能以 / 开头，不能包含 ..）。',
      invalidRef: '请填写不含空格和 .. 的分支、标签或提交标识。',
    },
  },
  plugins: {
    title: '插件管理',
    description: '通过后端管理接口提供受管插件。',
    sections: {
      label: '插件管理视图',
      catalog: '插件',
      featured: '精选管理',
    },
    newPlugin: '新建插件',
    refresh: '刷新',
    loading: '正在加载插件…',
    empty: '暂无受管插件',
    emptyFiltered: '没有符合当前筛选条件的插件',
    clearFilters: '清除筛选',
    total: (count) => `共 ${count} 个插件`,
    filterLabel: '按关键词筛选',
    filterPlaceholder: '名称、标识、标签、提供方',
    filters: {
      categoryLabel: '分类',
      allCategories: '全部分类',
      lifecycleLabel: '状态',
      allLifecycles: '全部状态',
    },
    bulk: {
      enableAll: '全部启用',
      disableAll: '全部停用',
      enableAllTitle: '启用全部已停用插件？',
      disableAllTitle: '停用全部已启用插件？',
      enableAllDescription: (scope: string) =>
        `${scope}的每个已停用插件都将变为启用并重新出现在市场中。草稿与已归档插件不受影响。`,
      disableAllDescription: (scope: string) =>
        `${scope}的每个已启用插件都将变为停用并从市场中消失。草稿与已归档插件不受影响。`,
      scopeAll: '本租户内',
      scopeCategory: (code: string) => `分类 ${code} 内`,
      done: (count: number, target: string) => `${count} 个插件已切换为${target}`,
    },
    table: {
      plugin: '插件',
      category: '分类',
      implementation: '实现方式',
      visibility: '可见范围',
      roles: '角色',
      status: '状态',
      install: '安装状态',
      version: '版本',
      updated: '更新时间',
      actions: '操作',
    },
    visibilityPolicy: {
      title: '按角色显示',
      toggle: '按角色限制可见插件',
      stateOn: '已开启',
      stateOff: '已关闭',
      off: '关闭 — 所有登录用户看到同一份已发布目录。',
      on: '开启 — 配置了可见角色的插件仅对拥有对应角色的用户显示；未配置角色的插件对所有角色开放。',
      loading: '正在加载可见性策略…',
      saving: '保存中…',
    },
    actions: {
      edit: '编辑',
      delete: '删除',
      more: '更多操作',
    },
    transitions: {
      activate: '启用',
      disable: '停用',
      archive: '归档',
    },
    confirmDelete: (name, pluginKey) =>
      `确定删除插件 ${name}（${pluginKey}）？该记录将被软删除并移出插件目录。`,
    notices: {
      created: '插件已创建',
      updated: (name) => `插件「${name}」已更新`,
      deleted: (name) => `插件「${name}」已删除`,
      statusChanged: (name, status) => `插件「${name}」已切换为「${status}」`,
    },
  },
  pluginForm: {
    fields: {
      pluginKey: '插件标识',
      name: '名称',
      description: '描述',
      category: '插件分类',
      versionLabel: '版本标签',
      implementation: '实现方式',
      visibility: '可见范围',
      installStatus: '安装状态',
      provider: '提供方',
      tags: '标签（逗号分隔）',
      manifest: '清单（JSON 对象）',
      cover: '封面图',
      featuredImage: '精选封面',
      screenshots: '效果图',
    },
    placeholders: {
      pluginKey: 'web-search',
    },
    uncategorized: '未分类',
    categoryPickerTitle: '选择插件分类',
    categoryPickerDescription: '选择该插件归档的市场分类。',
    cancel: '取消',
    createTitle: '创建插件',
    create: '创建',
    editTitle: (name) => `编辑插件 ${name}`,
    editSubtitle: (pluginKey, status) => `${pluginKey} · 状态 ${status}`,
    save: '保存',
    sourceRequired: '创建插件前，请先选择产物来源。',
    images: {
      coverHint: '展示在插件目录卡片与管理列表中，单张不超过 5 MiB。',
      featuredHint: '可选，精选位卡片使用的主视觉图。',
      screenshotsHint: (max) => `最多 ${max} 张，按此顺序展示。`,
      screenshotsBadge: (count) => `${count} 张效果图`,
      createHint: '请先保存插件，再在编辑抽屉中上传目录图片。',
      upload: {
        pickImage: '上传图片',
        replaceImage: '更换图片',
        removeImage: '移除图片',
        retryUpload: '重试上传',
        uploading: '上传中…',
        uploadFailed: '上传失败',
        invalidFileType: '仅支持图片文件。',
        fileTooLarge: '图片过大。',
        fileTooLargeDetail: '图片需小于 {max}。',
        emptyFile: '文件为空。',
        tooManyFiles: '选择的图片过多。',
        previewUnavailable: '预览不可用',
        chooseFromAlbum: '从相册选择',
        takePhoto: '拍照',
        cancel: '取消',
      },
    },
  },
  categories: {
    title: '插件分类管理',
    description: '通过后端管理接口提供插件市场分类注册表。',
    newCategory: '新建分类',
    refresh: '刷新',
    loading: '正在加载分类…',
    empty: '暂无插件分类',
    emptyFiltered: '没有符合当前筛选条件的分类',
    clearFilters: '清除筛选',
    total: (count) => `共 ${count} 个分类`,
    filterLabel: '按关键词筛选',
    filterPlaceholder: '名称、编码、描述',
    lifecycleLabel: '状态',
    allLifecycles: '全部状态',
    table: {
      category: '分类',
      code: '编码',
      sortOrder: '排序值',
      status: '状态',
      updated: '更新时间',
      actions: '操作',
    },
    actions: {
      edit: '编辑',
      delete: '删除',
      enable: '启用',
      disable: '停用',
      moveUp: '上移',
      moveDown: '下移',
    },
    confirmDelete: (name, categoryCode) =>
      `确定删除分类「${name}」（${categoryCode}）？该记录将被软删除并移出分类注册表；仍被插件引用的分类不能删除。`,
    bulk: {
      enableAll: '全部启用',
      disableAll: '全部停用',
      enableAllTitle: '启用全部已停用分类？',
      disableAllTitle: '停用全部已启用分类？',
      enableAllDescription: '本租户的每个已停用分类都将变为启用并重新出现在市场中。草稿与已归档分类不受影响。',
      disableAllDescription: '本租户的每个已启用分类都将变为停用，其下归档的插件也将从市场消失，直到重新启用。草稿与已归档分类不受影响。',
      done: (count: number, target: string) => `${count} 个分类已切换为${target}`,
    },
    notices: {
      created: (name) => `分类「${name}」已创建`,
      updated: (name) => `分类「${name}」已更新`,
      deleted: (name) => `分类「${name}」已删除`,
      statusChanged: (name, status) => `分类「${name}」已切换为「${status}」`,
      moved: (name) => `分类「${name}」排序已调整`,
    },
  },
  featured: {
    title: '精选管理',
    description: '维护插件市场展示的单项精选与集合精选。',
    newShelf: '新建精选位',
    refresh: '刷新',
    loading: '正在加载精选位…',
    empty: '暂无精选位',
    total: (count) => `共 ${count} 个精选位`,
    table: {
      shelf: '精选位',
      kind: '类型',
      members: '成员数',
      sortOrder: '排序值',
      visibility: '可见性',
      actions: '操作',
    },
    kind: {
      item: '单项',
      collection: '集合',
    },
    defaultVisibility: '公开（默认）',
    accessHint:
      '目录读取接口不返回精选位已存的可见范围与角色授权，此处显示平台默认值；保存时会写入编辑器中选定的值。',
    actions: {
      edit: '编辑',
      delete: '删除',
    },
    confirmDelete: (title, shelfCode) =>
      `确定删除精选位「${title}」（${shelfCode}）？成员会一并删除，插件市场将不再展示。`,
    notices: {
      created: (title) => `精选位「${title}」已创建`,
      updated: (title) => `精选位「${title}」已更新`,
      deleted: (title) => `精选位「${title}」已删除`,
    },
    form: {
      createTitle: '新建精选位',
      createSubtitle: '单项精选只放 1 个插件；集合精选至少放 1 个。',
      editTitle: (title) => `编辑精选位 ${title}`,
      editSubtitle: (shelfCode) => `${shelfCode} · 范围 plugin`,
      fields: {
        shelfCode: '精选位编码',
        kind: '类型',
        title: '标题',
        description: '描述',
        artworkUrl: '封面地址',
        sortOrder: '排序值',
        visibility: '可见范围',
        members: '成员',
      },
      placeholders: {
        shelfCode: 'editor-picks',
        title: '编辑器精选',
        artworkUrl: 'https://cdn.example.com/featured/editor-picks.png',
        sortOrder: '10',
      },
      codeImmutable: '精选位编码是目录寻址该精选位的主键，创建后不可修改。',
      kindItemHint: '单项精选只保留 1 个成员，再选会替换当前成员。',
      kindCollectionHint: '集合精选至少保留 1 个成员，并按下方顺序展示。',
      sortOrderHint: '数值越小越靠前；留空保持当前排序。',
      visibilityHint:
        '作用于精选位本身。目录读取接口不返回已存可见性，保存时会写入此处的选择。',
      artworkHint: '可选，精选卡片上展示的封面图。',
      membersItemHint: '请选择且仅选择 1 个插件。',
      membersCollectionHint: '至少选择 1 个插件，然后在下方调整成员顺序。',
      addSingleMember: '选择成员',
      addMember: '选择成员',
      replaceMember: '更换成员',
      noMembers: '尚未选择成员。',
      selectedCount: (count) => `已选 ${count} 项`,
      memberPickerTitle: '选择精选插件',
      memberPickerDescription: '在插件目录中搜索并选择该精选位展示的成员，成员以插件标识为准。',
      memberSearchPlaceholder: '按名称、标识、标签或提供方搜索插件',
      memberPickerEmpty: '没有匹配的插件。',
      memberPickerLoading: '正在加载插件…',
      memberPickerError: '无法加载插件目录。',
      displayName: '展示名称覆盖',
      displayDescription: '展示描述覆盖',
      installWithCollection: '随集合安装',
      installWithCollectionHint: '开启后，一键安装该集合会同时安装此成员。',
      removeMember: '移除成员',
      moveUp: '上移',
      moveDown: '下移',
      cancel: '取消',
      create: '创建',
      save: '保存',
    },
    errors: {
      shelfCodeInvalid:
        '精选位编码必须符合 ^[a-z0-9][a-z0-9_-]{1,127}$（小写字母、数字、连字符、下划线）。',
      titleRequired: '请输入精选位标题。',
      sortOrderInvalid: '排序值必须是整数。',
      itemMemberRequired: '单项精选必须且只能有 1 个成员。',
      collectionMemberRequired: '集合精选至少需要 1 个成员。',
    },
  },
  categoryForm: {
    fields: {
      categoryCode: '分类编码',
      name: '名称',
      description: '描述',
      sortOrder: '排序值',
    },
    placeholders: {
      categoryCode: 'search-tools',
      sortOrder: '自动（追加到末尾）',
    },
    createTitle: '新建分类',
    createSubtitle: '为插件市场分类注册表新增一个分类节点。',
    editTitle: (name) => `编辑分类 ${name}`,
    editSubtitle: (categoryCode, status) => `${categoryCode} · 状态 ${status}`,
    codeImmutable: '分类编码是注册表主键，创建后不可修改。',
    sortOrderHint: '分类在注册表中的位置；新建时留空将追加到最后一个分类之后。',
    cancel: '取消',
    create: '创建',
    save: '保存',
  },
  pagination: {
    previous: '上一页',
    next: '下一页',
    pageSize: '每页行数',
    page: (page, totalPages) => `第 ${page} / ${totalPages} 页`,
    showing: (start, end, total) => `显示第 ${start} - ${end} 条，共 ${total} 条`,
  },
  labels: {
    status: {
      draft: '草稿',
      active: '启用',
      disabled: '停用',
      archived: '归档',
      deleted: '已删除',
    },
    visibility: {
      private: '私有',
      organization: '组织',
      tenant: '租户',
      public: '公开',
    },
    installStatus: {
      available: '可用',
      installed: '已安装',
      disabled: '已停用',
    },
  },
  errors: {
    manifestNotObject: '清单必须是 JSON 对象',
    manifestNotJson: '清单不是合法的 JSON',
    installStatusInvalid: '安装状态必须是 available、installed 或 disabled 之一',
    sortOrderInvalid: '排序值必须是整数',
    categoryCodeInvalid:
      '分类编码必须符合 ^[a-z0-9][a-z0-9_-]{1,127}$（小写字母、数字、连字符、下划线）。',
    runtimeNotConfigured:
      '插件管理运行时尚未配置：请在渲染 PluginsPage 之前调用 configurePluginsAdminRuntime({ getBackendSdkClient, getDriveSdkClient })',
  },
};

export const PLUGINS_ADMIN_COPY: Record<'en' | 'zh', PluginsAdminCopy> = { en, zh };

function documentLanguage(): 'en' | 'zh' {
  if (typeof document === 'undefined') {
    return 'en';
  }
  return document.documentElement.lang.toLowerCase().startsWith('zh') ? 'zh' : 'en';
}

/** Resolve the copy bundle for the current host document language, outside React. */
export function resolvePluginsAdminCopy(): PluginsAdminCopy {
  return PLUGINS_ADMIN_COPY[documentLanguage()];
}

export function usePluginsAdminLocale(): 'en' | 'zh' {
  const [language, setLanguage] = useState(documentLanguage);
  useEffect(() => {
    const update = () => setLanguage(documentLanguage());
    update();
    const observer = new MutationObserver(update);
    observer.observe(document.documentElement, {
      attributes: true,
      attributeFilter: ['lang'],
    });
    return () => observer.disconnect();
  }, []);
  return language;
}

export function usePluginsAdminCopy(): PluginsAdminCopy {
  const language = usePluginsAdminLocale();
  return PLUGINS_ADMIN_COPY[language];
}
