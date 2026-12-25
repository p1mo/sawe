use std::any::TypeId;
use std::collections::{BTreeMap, HashMap};

use salvo::http::Method;
use salvo::routing::{FilterInfo, Router};

use super::record::{records, SitemapRecord};
use super::{ChangeFreq, Priority, SitemapError, SitemapUrl};

#[derive(Clone, Debug)]
pub(crate) struct FoundRoute {
    pub(crate) path: String,
    pub(crate) name: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) changefreq: Option<ChangeFreq>,
    pub(crate) priority: Option<Priority>,
    pub(crate) lastmod: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Registry {
    by_type: HashMap<TypeId, &'static SitemapRecord>,
    by_name: HashMap<&'static str, Vec<&'static SitemapRecord>>,
}

impl Registry {
    pub(crate) fn load() -> Self {
        let mut by_type = HashMap::new();
        let mut by_name: HashMap<&'static str, Vec<&'static SitemapRecord>> = HashMap::new();
        for record in records() {
            by_type.entry((record.type_id)()).or_insert(record);
            by_name.entry(record.name).or_default().push(record);
        }
        Self { by_type, by_name }
    }

    pub(crate) fn by_type(&self, type_id: TypeId) -> Option<&'static SitemapRecord> {
        self.by_type.get(&type_id).copied()
    }

    pub(crate) fn by_name(&self, name: &str) -> Result<&'static SitemapRecord, SitemapError> {
        match self.by_name.get(name).map(Vec::as_slice) {
            Some([record]) => Ok(*record),
            Some([]) | None => Err(SitemapError::UnknownName {
                name: name.to_owned(),
            }),
            Some(_) => Err(SitemapError::AmbiguousName {
                name: name.to_owned(),
            }),
        }
    }
}

pub(crate) fn discover(router: &Router) -> BTreeMap<String, FoundRoute> {
    let registry = Registry::load();
    let mut found = BTreeMap::new();
    collect(router, "", true, false, &registry, &mut found);
    found
}

fn collect(
    router: &Router,
    parent_path: &str,
    parent_is_get: bool,
    parent_is_opaque: bool,
    registry: &Registry,
    output: &mut BTreeMap<String, FoundRoute>,
) {
    let mut path = parent_path.to_owned();
    let mut is_get = parent_is_get;
    let mut opaque = parent_is_opaque;

    for filter in router.filters() {
        match filter.info() {
            FilterInfo::Path(segment) => {
                path = join_paths(&path, &segment);
            }
            FilterInfo::Method(method) => {
                if method != Method::GET {
                    is_get = false;
                }
            }
            FilterInfo::Host(_)
            | FilterInfo::Scheme(_)
            | FilterInfo::Port(_)
            | FilterInfo::Other(_) => {
                opaque = true;
            }
        }
    }

    if is_get && !opaque && is_static_path(&path) {
        if let Some(goal) = router.goal.as_ref() {
            let meta = registry.by_type(goal.type_id());
            if !meta.is_some_and(|record| record.exclude || record.noindex) {
                let route = route_from_meta(normalize_path(&path), meta);
                output.entry(route.path.clone()).or_insert(route);
            }
        }
    }

    for child in router.routers() {
        collect(child, &path, is_get, opaque, registry, output);
    }
}

pub(crate) fn route_from_meta(path: String, meta: Option<&SitemapRecord>) -> FoundRoute {
    let priority = meta.and_then(|record| record.priority).and_then(|value| {
        // The attribute macro rejects out-of-range priorities before they are registered.
        Priority::new(value).ok()
    });
    FoundRoute {
        path,
        name: meta.map(|record| record.name.to_owned()),
        description: meta.and_then(|record| record.description.map(str::to_owned)),
        changefreq: meta.and_then(|record| record.changefreq),
        priority,
        lastmod: meta.and_then(|record| record.lastmod.map(str::to_owned)),
    }
}

impl From<FoundRoute> for SitemapUrl {
    fn from(route: FoundRoute) -> Self {
        Self::from_found(route)
    }
}

/// Join a parent path and a child route segment.
pub(crate) fn join_paths(parent: &str, child: &str) -> String {
    let parent = parent.trim_matches('/');
    let child = child.trim_matches('/');
    match (parent.is_empty(), child.is_empty()) {
        (true, true) => "/".to_owned(),
        (true, false) => format!("/{child}"),
        (false, true) => format!("/{parent}"),
        (false, false) => format!("/{parent}/{child}"),
    }
}

/// Normalize paths to a consistent leading-slash format.
pub(crate) fn normalize_path(path: &str) -> String {
    let path = path.trim_matches('/');
    if path.is_empty() {
        "/".to_owned()
    } else {
        format!("/{path}")
    }
}

/// Exclude Salvo parameters and wildcard route patterns.
pub(crate) fn is_static_path(path: &str) -> bool {
    !path
        .chars()
        .any(|character| matches!(character, '{' | '}' | '*'))
}

/// Every `GET` route pattern of `router` with its `#[sitemap]` record, parameter routes too.
#[cfg(feature = "seo")]
pub(crate) fn page_records(router: &Router) -> Vec<(String, Option<&'static SitemapRecord>)> {
    fn walk(
        router: &Router,
        parent_path: &str,
        parent_is_get: bool,
        registry: &Registry,
        output: &mut Vec<(String, Option<&'static SitemapRecord>)>,
    ) {
        let mut path = parent_path.to_owned();
        let mut is_get = parent_is_get;
        for filter in router.filters() {
            match filter.info() {
                FilterInfo::Path(segment) => path = join_paths(&path, &segment),
                FilterInfo::Method(method) => is_get = is_get && method == Method::GET,
                _ => {}
            }
        }
        if is_get {
            if let Some(goal) = router.goal.as_ref() {
                output.push((path.clone(), registry.by_type(goal.type_id())));
            }
        }
        for child in router.routers() {
            walk(child, &path, is_get, registry, output);
        }
    }

    let mut output = Vec::new();
    walk(router, "", true, &Registry::load(), &mut output);
    output
}
