use serde::Deserialize;

use sdkwork_plugins_contract::PluginLifecycleStatus;
use sdkwork_utils_rust::{CatalogViewFilter, CatalogViewQuery};

use crate::response::ApiProblem;

/// Standard GET list query parameters (`API_SPEC.md` section 14.1) plus the
/// catalog view filters (`category_code`, `role_codes`).
#[derive(Debug, Default, Deserialize)]
pub struct SdkWorkListQuery {
    #[serde(
        default,
        deserialize_with = "sdkwork_utils_rust::serde_query_int::option_i32"
    )]
    pub page: Option<i32>,
    #[serde(
        default,
        deserialize_with = "sdkwork_utils_rust::serde_query_int::option_i32"
    )]
    pub page_size: Option<i32>,
    pub cursor: Option<String>,
    pub q: Option<String>,
    /// Optional lifecycle narrowing for the backend-admin listings
    /// (`draft|active|disabled|archived`). This DTO is backend-only; the app
    /// catalog queries already pin `active` in the store.
    pub lifecycle_status: Option<String>,
    /// The shared catalog view vocabulary: one registry category code (`all`
    /// keeps every category) plus the caller's comma-separated IAM role codes.
    #[serde(flatten)]
    pub catalog: CatalogViewQuery,
}

impl SdkWorkListQuery {
    pub fn validate(&self) -> Result<(), ApiProblem> {
        let cursor = self
            .cursor
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        if cursor.is_some() {
            return Err(ApiProblem::bad_request(
                "cursor pagination is not supported yet; use page and page_size",
            ));
        }
        // An out-of-range window is rejected (`40003`) rather than clamped: a
        // client that asked for more rows than the operation serves must learn
        // it, not silently receive a smaller page.
        sdkwork_utils_rust::http_api::validated_offset_list_params(
            self.page.map(i64::from),
            self.page_size.map(i64::from),
        )
        .map(|_| ())
        .map_err(|_| {
            ApiProblem::invalid_parameter(format!(
                "page must be between 1 and {}, page_size must be between 1 and {}",
                sdkwork_utils_rust::http_api::MAX_LIST_PAGE,
                sdkwork_utils_rust::http_api::MAX_LIST_PAGE_SIZE
            ))
        })
    }

    pub fn effective_page_size(&self) -> i32 {
        self.page_size.unwrap_or(20).clamp(1, 200)
    }

    pub fn effective_page(&self) -> i32 {
        self.page.unwrap_or(1).max(1)
    }

    pub fn search_keyword(&self) -> Option<&str> {
        normalized_keyword(self.q.as_deref())
    }

    /// Parses the admin lifecycle narrowing. Unknown values and `deleted`
    /// (soft-deleted rows are never listable) are a typed `40003` rejection
    /// instead of a silently widened listing.
    pub fn lifecycle_status_filter(&self) -> Result<Option<PluginLifecycleStatus>, ApiProblem> {
        parse_lifecycle_status(self.lifecycle_status.as_deref())
    }

    /// Normalized catalog view: the default keeps every category and role.
    pub fn catalog_filter(&self) -> CatalogViewFilter {
        self.catalog.to_filter()
    }
}

/// Public-market featured-shelf list query: the shared list window plus the
/// catalog `scope` (fixed to `plugin` by this service).
#[derive(Debug, Default, Deserialize)]
pub struct PublicFeaturedShelfListQuery {
    #[serde(flatten)]
    pub pagination: SdkWorkListQuery,
    pub scope: Option<String>,
}

/// The filter vocabulary of `pluginsAdmin.summarizePlugins`: the list query's
/// keyword, catalog view and lifecycle narrowing without pagination fields.
/// Page tokens are not part of the summary contract and never alter its
/// aggregate.
#[derive(Debug, Default, Deserialize)]
pub struct PluginSummaryQuery {
    pub q: Option<String>,
    pub lifecycle_status: Option<String>,
    #[serde(flatten)]
    pub catalog: CatalogViewQuery,
}

impl PluginSummaryQuery {
    pub fn search_keyword(&self) -> Option<&str> {
        normalized_keyword(self.q.as_deref())
    }

    pub fn lifecycle_status_filter(&self) -> Result<Option<PluginLifecycleStatus>, ApiProblem> {
        parse_lifecycle_status(self.lifecycle_status.as_deref())
    }

    pub fn catalog_filter(&self) -> CatalogViewFilter {
        self.catalog.to_filter()
    }
}

fn normalized_keyword(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn parse_lifecycle_status(
    value: Option<&str>,
) -> Result<Option<PluginLifecycleStatus>, ApiProblem> {
    let Some(raw) = normalized_keyword(value) else {
        return Ok(None);
    };
    match raw.to_ascii_lowercase().as_str() {
        "draft" => Ok(Some(PluginLifecycleStatus::Draft)),
        "active" => Ok(Some(PluginLifecycleStatus::Active)),
        "disabled" => Ok(Some(PluginLifecycleStatus::Disabled)),
        "archived" => Ok(Some(PluginLifecycleStatus::Archived)),
        _ => Err(ApiProblem::invalid_parameter(format!(
            "lifecycle_status must be one of draft, active, disabled, archived; got {raw}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query_with(category_code: Option<&str>, role_codes: Option<&str>) -> SdkWorkListQuery {
        SdkWorkListQuery {
            catalog: CatalogViewQuery {
                category_code: category_code.map(str::to_string),
                role_codes: role_codes.map(str::to_string),
            },
            ..Default::default()
        }
    }

    #[test]
    fn rejects_cursor_pagination() {
        let query = SdkWorkListQuery {
            cursor: Some("cursor-1".into()),
            ..Default::default()
        };
        assert!(query.validate().is_err());
    }

    #[test]
    fn effective_page_size_defaults_and_clamps() {
        let default_query = SdkWorkListQuery::default();
        assert_eq!(default_query.effective_page_size(), 20);

        let oversized = SdkWorkListQuery {
            page_size: Some(500),
            ..Default::default()
        };
        assert_eq!(oversized.effective_page_size(), 200);
    }

    /// `PAGINATION_SPEC` §3: an out-of-range window is rejected (`40003`), not
    /// clamped — a caller that asked for more rows than the operation serves
    /// must see the failure instead of silently receiving a smaller page.
    #[test]
    fn validate_rejects_an_out_of_range_page_window() {
        for query in [
            SdkWorkListQuery {
                page: Some(0),
                ..Default::default()
            },
            SdkWorkListQuery {
                page: Some(10_001),
                ..Default::default()
            },
            SdkWorkListQuery {
                page_size: Some(0),
                ..Default::default()
            },
            SdkWorkListQuery {
                page_size: Some(201),
                ..Default::default()
            },
        ] {
            let error = query
                .validate()
                .expect_err("out-of-range paging must be rejected");
            assert!(
                format!("{error:?}").contains("page must be between 1 and"),
                "expected the invalid-parameter message, got {error:?}"
            );
        }

        assert!(SdkWorkListQuery {
            page: Some(2),
            page_size: Some(200),
            ..Default::default()
        }
        .validate()
        .is_ok());
    }

    /// The admin lifecycle narrowing parses the four listable statuses and
    /// rejects everything else (including `deleted`) instead of widening.
    #[test]
    fn lifecycle_status_filter_parses_only_listable_statuses() {
        let query = |value: Option<&str>| SdkWorkListQuery {
            lifecycle_status: value.map(str::to_string),
            ..Default::default()
        };
        assert_eq!(
            query(None).lifecycle_status_filter().expect("omitted"),
            None
        );
        let rejected = query(Some("disordered"))
            .lifecycle_status_filter()
            .expect_err("unknown status must be rejected");
        assert!(
            format!("{rejected:?}").contains("lifecycle_status must be one of"),
            "expected the lifecycle narrowing message, got {rejected:?}"
        );
        assert_eq!(
            query(Some("ACTIVE"))
                .lifecycle_status_filter()
                .expect("active"),
            Some(PluginLifecycleStatus::Active)
        );
        assert_eq!(
            query(Some(" disabled "))
                .lifecycle_status_filter()
                .expect("disabled"),
            Some(PluginLifecycleStatus::Disabled)
        );
        assert!(query(Some("deleted")).lifecycle_status_filter().is_err());
    }

    #[test]
    fn search_keyword_trims_blank_values() {
        let query = SdkWorkListQuery {
            q: Some("  ping  ".into()),
            ..Default::default()
        };
        assert_eq!(query.search_keyword(), Some("ping"));

        let blank = SdkWorkListQuery {
            q: Some("   ".into()),
            ..Default::default()
        };
        assert_eq!(blank.search_keyword(), None);
    }

    #[test]
    fn catalog_filter_keeps_all_data_and_narrows_by_category() {
        let all_data = query_with(None, None).catalog_filter();
        assert!(all_data.is_all_data());
        assert!(all_data.allows(Some("data-retrieval"), &[]));
        assert!(all_data.allows(Some("image-processing"), &[]));

        let by_category = query_with(Some("image-processing"), None).catalog_filter();
        assert_eq!(by_category.category_code(), Some("image-processing"));
        assert!(by_category.allows(Some("image-processing"), &[]));
        assert!(!by_category.allows(Some("data-retrieval"), &[]));

        let all_selector = query_with(Some("all"), None).catalog_filter();
        assert!(all_selector.is_all_data());
        assert!(all_selector.allows(Some("data-retrieval"), &[]));
        assert!(all_selector.allows(Some("image-processing"), &[]));
    }

    #[test]
    fn catalog_filter_keeps_open_records_plus_the_named_role() {
        let auditor = ["org_auditor".to_string()];
        let finance = ["org_finance".to_string()];

        let operator = query_with(None, Some("org_auditor")).catalog_filter();
        assert_eq!(
            operator.role_codes(),
            ["org_auditor".to_string()].as_slice()
        );
        assert!(operator.allows(Some("data-retrieval"), &[]));
        assert!(operator.allows(Some("document-processing"), &auditor));
        assert!(!operator.allows(Some("document-processing"), &finance));

        let composed = query_with(Some("document-processing"), Some("org_admin")).catalog_filter();
        assert!(!composed.allows(Some("document-processing"), &auditor));
    }

    #[test]
    fn wire_form_parses_through_the_dto() {
        let query: SdkWorkListQuery =
            serde_urlencoded::from_str("category_code=all&role_codes=org_admin,org_auditor")
                .expect("list query parses");
        assert_eq!(query.page, None);
        let filter = query.catalog_filter();
        assert_eq!(filter.category_code(), None);
        assert_eq!(
            filter.role_codes(),
            ["org_admin".to_string(), "org_auditor".to_string()].as_slice()
        );
    }

    #[test]
    fn summary_query_parses_the_list_filters_without_pagination() {
        let query: PluginSummaryQuery = serde_urlencoded::from_str(
            "q=image&category_code=image-processing&role_codes=org_admin,org_auditor&lifecycle_status=active",
        )
        .expect("summary query parses");
        assert_eq!(query.search_keyword(), Some("image"));
        assert_eq!(
            query
                .lifecycle_status_filter()
                .expect("active lifecycle filter"),
            Some(PluginLifecycleStatus::Active)
        );
        let filter = query.catalog_filter();
        assert_eq!(filter.category_code(), Some("image-processing"));
        assert_eq!(
            filter.role_codes(),
            ["org_admin".to_string(), "org_auditor".to_string()].as_slice()
        );
    }
}
