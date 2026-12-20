//! Named [`sqlx`] pools in a Salvo [`Depot`](salvo::Depot).
//!
//! Enable `db-pg` ([`sqlx::PgPool`]), `db-sqlite` ([`sqlx::SqlitePool`]), or `db`
//! ([`sqlx::AnyPool`]). `db-pg` wins if it is combined with `db-sqlite`.
//!
//! ```ignore
//! let db = Database::<&str>::new();
//! db.open("main", &std::env::var("DATABASE_URL")?).await?;
//!
//! let router = Router::new()
//!     .hoop(InjectDatabase::new(db))
//!     .get(list_users);
//!
//! #[handler]
//! async fn list_users(depot: &mut Depot) -> Result<String, DatabaseError> {
//!     let pool = depot.database("main").await?;
//!     let n: i64 = sqlx::query_scalar("select count(*) from users")
//!         .fetch_one(&pool)
//!         .await?;
//!     Ok(n.to_string())
//! }
//! ```
//!
//! `"main"` selects `Database<&str>`. An enum key works the same way. For a
//! `String` you still need afterwards, use `depot.registry::<String>()?.require(name)`.
//!
//! Pool size and timeouts are [`ConnPoolOptions`]:
//! `db.open_with("main", &url, ConnPoolOptions::new().max_connections(20)).await?`.
//!
//! `json`, `uuid`, and `time` bind on Postgres and SQLite. `ipnet` binds on
//! Postgres only. `AnyPool` (`db`) does not encode these types.
//!
//! Returning [`DatabaseError`] from a handler renders a 500 and leaves the SQL
//! driver text out of the response.

use std::borrow::Borrow;
use std::collections::HashMap;
use std::fmt;
use std::hash::Hash;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

use salvo::prelude::{
    Depot, FlowCtrl, Handler, Request, Response, StatusError, Writer, async_trait,
};

pub use sqlx;

/// [`sqlx::PgPool`], [`sqlx::SqlitePool`], or [`sqlx::AnyPool`], from the enabled feature.
#[cfg(feature = "db-pg")]
pub type ConnPool = sqlx::PgPool;
#[cfg(all(feature = "db-sqlite", not(feature = "db-pg")))]
pub type ConnPool = sqlx::SqlitePool;
#[cfg(all(feature = "db", not(feature = "db-sqlite"), not(feature = "db-pg")))]
pub type ConnPool = sqlx::AnyPool;

/// [`sqlx`] pool options for [`ConnPool`]: max connections, timeouts, and callbacks.
#[cfg(feature = "db-pg")]
pub type ConnPoolOptions = sqlx::postgres::PgPoolOptions;
#[cfg(all(feature = "db-sqlite", not(feature = "db-pg")))]
pub type ConnPoolOptions = sqlx::sqlite::SqlitePoolOptions;
#[cfg(all(feature = "db", not(feature = "db-sqlite"), not(feature = "db-pg")))]
pub type ConnPoolOptions = sqlx::any::AnyPoolOptions;

/// `"postgres"`, `"sqlite"`, or `"any"`.
#[cfg(feature = "db-pg")]
pub const DRIVER: &str = "postgres";
#[cfg(all(feature = "db-sqlite", not(feature = "db-pg")))]
pub const DRIVER: &str = "sqlite";
#[cfg(all(feature = "db", not(feature = "db-sqlite"), not(feature = "db-pg")))]
pub const DRIVER: &str = "any";

/// Register drivers for [`sqlx::AnyPool`]. No-op for `db-pg` and `db-sqlite`.
///
/// Safe to call more than once. An `AnyPool` panics on connect if this never ran,
/// and a concrete driver feature (`sqlx/postgres` or `sqlx/sqlite`) still has to
/// be enabled or the installed set is empty.
pub fn install_drivers() {
    #[cfg(all(feature = "db", not(feature = "db-sqlite"), not(feature = "db-pg")))]
    sqlx::any::install_default_drivers();
}

/// Open a pool with default options and return it. Does not store it.
pub async fn connect(url: &str) -> Result<ConnPool, DatabaseError> {
    connect_with(url, ConnPoolOptions::new()).await
}

/// Open a pool with `options` and return it. Does not store it; use [`Database::open_with`].
pub async fn connect_with(url: &str, options: ConnPoolOptions) -> Result<ConnPool, DatabaseError> {
    install_drivers();
    Ok(options.connect(url).await?)
}

/// Named pools shared by every clone, including one stored in a [`Depot`](salvo::Depot).
///
/// Register pools at startup with [`open`](Self::open), then
/// [`InjectDatabase`] so handlers can call [`Depot::database`](DatabaseDepotExt::database).
pub struct Database<K = &'static str> {
    inner: Arc<RwLock<HashMap<K, ConnPool>>>,
}

impl<K> Clone for Database<K> {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }
}

impl<K> fmt::Debug for Database<K>
where
    K: fmt::Debug + Eq + Hash,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let keys = self
            .read()
            .keys()
            .map(|key| format!("{key:?}"))
            .collect::<Vec<_>>();
        f.debug_struct("Database")
            .field("driver", &DRIVER)
            .field("keys", &keys)
            .finish()
    }
}

impl<K> Default for Database<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K> Database<K> {
    /// Empty registry. Also installs `AnyPool` drivers when the `db` feature is active.
    pub fn new() -> Self {
        install_drivers();
        Self {
            inner: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Number of registered pools.
    pub fn len(&self) -> usize {
        self.read().len()
    }

    /// `true` when nothing has been registered.
    pub fn is_empty(&self) -> bool {
        self.read().is_empty()
    }

    fn read(&self) -> RwLockReadGuard<'_, HashMap<K, ConnPool>> {
        self.inner.read().unwrap_or_else(|err| err.into_inner())
    }

    fn write(&self) -> RwLockWriteGuard<'_, HashMap<K, ConnPool>> {
        self.inner.write().unwrap_or_else(|err| err.into_inner())
    }
}

impl<K> Database<K>
where
    K: Eq + Hash,
{
    /// Store `pool` under `key`, replacing a pool already stored there.
    pub fn insert(&self, key: K, pool: ConnPool) -> Option<ConnPool> {
        self.write().insert(key, pool)
    }

    /// `true` when `key` is registered.
    pub fn contains<Q>(&self, key: &Q) -> bool
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.read().contains_key(key)
    }

    /// Clone of the pool stored under `key`. The clone is only a new handle.
    pub fn get<Q>(&self, key: &Q) -> Option<ConnPool>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.read().get(key).cloned()
    }

    /// Remove and return the pool stored under `key`.
    pub fn remove<Q>(&self, key: &Q) -> Option<ConnPool>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.write().remove(key)
    }

    /// Registered keys, cloned out from under the lock.
    pub fn keys(&self) -> Vec<K>
    where
        K: Clone,
    {
        self.read().keys().cloned().collect()
    }

    /// [`get`](Self::get), or [`DatabaseError::PoolNotFound`].
    pub fn require<Q>(&self, key: &Q) -> Result<ConnPool, DatabaseError>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + fmt::Debug + ?Sized,
    {
        self.get(key).ok_or_else(|| DatabaseError::PoolNotFound {
            key: format!("{key:?}"),
        })
    }

    /// Connect to `url` with default options and store the pool under `key`.
    pub async fn open(&self, key: K, url: &str) -> Result<ConnPool, DatabaseError> {
        self.open_with(key, url, ConnPoolOptions::new()).await
    }

    /// Connect to `url` with `options` and store the pool under `key`.
    ///
    /// ```ignore
    /// db.open_with("main", &url, ConnPoolOptions::new().max_connections(20))
    ///     .await?;
    /// ```
    pub async fn open_with(
        &self,
        key: K,
        url: &str,
        options: ConnPoolOptions,
    ) -> Result<ConnPool, DatabaseError> {
        let pool = connect_with(url, options).await?;
        self.insert(key, pool.clone());
        Ok(pool)
    }
}

/// Hoop that inserts this registry into each request.
///
/// ```ignore
/// Router::new().hoop(InjectDatabase::new(db))
/// ```
#[derive(Clone)]
pub struct InjectDatabase<K> {
    db: Database<K>,
}

impl<K> InjectDatabase<K> {
    /// Wrap `db` so it can be passed to [`Router::hoop`](salvo::Router::hoop).
    pub fn new(db: Database<K>) -> Self {
        Self { db }
    }
}

impl<K> fmt::Debug for InjectDatabase<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InjectDatabase").finish_non_exhaustive()
    }
}

#[async_trait]
impl<K> Handler for InjectDatabase<K>
where
    K: Eq + Hash + Send + Sync + 'static,
{
    async fn handle(
        &self,
        _req: &mut Request,
        depot: &mut Depot,
        _res: &mut Response,
        _ctrl: &mut FlowCtrl,
    ) {
        depot.insert_typed(self.db.clone());
    }
}

/// Read a pool from the current request.
///
/// ```ignore
/// let pool = depot.database("main").await?;
/// ```
///
/// This does not open a connection. It returns the pool already registered
/// under that key.
pub trait DatabaseDepotExt {
    /// Registry inserted by [`InjectDatabase`], or [`DatabaseError::NotInjected`].
    fn registry<K>(&self) -> Result<&Database<K>, DatabaseError>
    where
        K: Eq + Hash + Send + Sync + 'static;

    /// Pool registered under `key`. The key type is inferred from the argument.
    fn database<K>(
        &self,
        key: K,
    ) -> impl std::future::Future<Output = Result<ConnPool, DatabaseError>> + Send
    where
        K: Eq + Hash + fmt::Debug + Send + Sync + 'static;
}

impl DatabaseDepotExt for Depot {
    fn registry<K>(&self) -> Result<&Database<K>, DatabaseError>
    where
        K: Eq + Hash + Send + Sync + 'static,
    {
        self.get_typed::<Database<K>>()
            .map_err(|_| DatabaseError::NotInjected)
    }

    fn database<K>(
        &self,
        key: K,
    ) -> impl std::future::Future<Output = Result<ConnPool, DatabaseError>> + Send
    where
        K: Eq + Hash + fmt::Debug + Send + Sync + 'static,
    {
        let result = self.registry::<K>().and_then(|db| db.require(&key));
        async move { result }
    }
}

/// Missing registry, missing pool, or a failure while opening one.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum DatabaseError {
    /// [`Database`] was never inserted into this request's depot.
    #[error("database registry is not in the depot")]
    NotInjected,

    /// `key` is not in the registry.
    #[error("database pool not found for key {key}")]
    PoolNotFound { key: String },

    /// [`sqlx`] failed while opening a pool.
    #[error(transparent)]
    SqlxError(#[from] sqlx::Error),
}

#[async_trait]
impl Writer for DatabaseError {
    async fn write(self, _req: &mut Request, _depot: &mut Depot, res: &mut Response) {
        let status = match self {
            Self::NotInjected => {
                StatusError::internal_server_error().brief("database is not configured")
            }
            Self::PoolNotFound { .. } => {
                StatusError::internal_server_error().brief("database pool not found")
            }
            Self::SqlxError(_) => {
                StatusError::internal_server_error().brief("database request failed")
            }
        };
        res.render(status);
    }
}
