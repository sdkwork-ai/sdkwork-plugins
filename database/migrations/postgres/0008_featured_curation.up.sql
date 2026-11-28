-- sdkwork:migration
-- id: 0008_featured_curation
-- engine: postgres
-- module: sdkwork-plugins
-- purpose: Give curation its own model. A featured placement is a shelf that
--   holds either one item or a collection of items, and the shelf is asked for
--   by scope — plugin, skill, mcp or expert — so the same module feeds every
--   catalog without any surface owning the others' tables. Members are logical
--   references (item_key), resolved by the surface that owns the records, which
--   is what keeps curation coupled to nothing.
-- reversible: true
-- rollback: down-migration
-- transactional: true
-- lock: lightweight
-- lock_timeout: 2s
-- statement_timeout: 30s

BEGIN;

-- One curated placement: a single item or a collection of items.
CREATE TABLE IF NOT EXISTS ai_featured_shelf (
    id BIGINT NOT NULL PRIMARY KEY,
    uuid VARCHAR(64) NOT NULL,
    tenant_id BIGINT NOT NULL,
    organization_id BIGINT NOT NULL DEFAULT 0,
    -- Stable handle the catalog and the seeds address a shelf by.
    shelf_code VARCHAR(128) NOT NULL,
    -- Which catalog this shelf curates.
    scope VARCHAR(32) NOT NULL,
    -- Presentation intent: a single card ('item') or a collection card that
    -- opens its member list ('collection').
    kind VARCHAR(16) NOT NULL DEFAULT 'item',
    title VARCHAR(255) NOT NULL,
    description TEXT,
    title_locales_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    description_locales_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    artwork_url VARCHAR(1024),
    sort_order INTEGER NOT NULL DEFAULT 0,
    visibility VARCHAR(16) NOT NULL DEFAULT 'public',
    allowed_role_codes_json JSONB NOT NULL DEFAULT '[]'::jsonb,
    attributes_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    lifecycle_status SMALLINT NOT NULL DEFAULT 1,
    version BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    deleted_at TIMESTAMPTZ,
    UNIQUE (uuid),
    UNIQUE (tenant_id, scope, shelf_code),
    CONSTRAINT ck_ai_featured_shelf_scope
        CHECK (scope IN ('plugin', 'skill', 'mcp', 'expert')),
    CONSTRAINT ck_ai_featured_shelf_kind
        CHECK (kind IN ('item', 'collection')),
    CONSTRAINT ck_ai_featured_shelf_visibility
        CHECK (visibility IN ('private', 'organization', 'tenant', 'public')),
    CONSTRAINT ck_ai_featured_shelf_title_locales
        CHECK (jsonb_typeof(title_locales_json) = 'object'),
    CONSTRAINT ck_ai_featured_shelf_description_locales
        CHECK (jsonb_typeof(description_locales_json) = 'object'),
    CONSTRAINT ck_ai_featured_shelf_roles
        CHECK (jsonb_typeof(allowed_role_codes_json) = 'array'),
    CONSTRAINT ck_ai_featured_shelf_attributes
        CHECK (jsonb_typeof(attributes_json) = 'object')
);

-- The members of a shelf. A single-item shelf holds exactly one row; a
-- collection holds one row per member. item_key is a logical reference into the
-- owning surface, never a foreign key across surfaces.
CREATE TABLE IF NOT EXISTS ai_featured_shelf_item (
    id BIGINT NOT NULL PRIMARY KEY,
    uuid VARCHAR(64) NOT NULL,
    tenant_id BIGINT NOT NULL,
    featured_id BIGINT NOT NULL,
    item_key VARCHAR(128) NOT NULL,
    display_name VARCHAR(255),
    display_description TEXT,
    sort_order INTEGER NOT NULL DEFAULT 0,
    -- Whether a one-click "install the collection" includes this member.
    install_with_collection BOOLEAN NOT NULL DEFAULT TRUE,
    attributes_json JSONB NOT NULL DEFAULT '{}'::jsonb,
    lifecycle_status SMALLINT NOT NULL DEFAULT 1,
    version BIGINT NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP,
    created_by BIGINT NOT NULL DEFAULT 0,
    updated_by BIGINT NOT NULL DEFAULT 0,
    deleted_at TIMESTAMPTZ,
    UNIQUE (uuid),
    UNIQUE (featured_id, item_key),
    CONSTRAINT ck_ai_featured_shelf_item_attributes
        CHECK (jsonb_typeof(attributes_json) = 'object')
);

CREATE INDEX IF NOT EXISTS idx_ai_featured_shelf_tenant_scope
    ON ai_featured_shelf (tenant_id, scope, lifecycle_status, sort_order);

CREATE INDEX IF NOT EXISTS idx_ai_featured_shelf_item_featured
    ON ai_featured_shelf_item (featured_id, sort_order);

-- Reverse lookup: every shelf an item is curated into.
CREATE INDEX IF NOT EXISTS idx_ai_featured_shelf_item_key
    ON ai_featured_shelf_item (tenant_id, item_key);

COMMIT;
