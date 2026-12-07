use salvo::prelude::*;


pub use sqlx;


#[cfg(all(feature = "db", not(feature = "db-sqlite"), not(feature = "db-pg")))]
pub type ConnPool = sqlx::AnyPool;
#[cfg(all(feature = "db-sqlite", not(feature = "db-pg")))]
pub type ConnPool = sqlx::SqlitePool;
#[cfg(all(feature = "db-pg", not(feature = "db-sqlite")))]
pub type ConnPool = sqlx::PgPool;



pub enum DbKind {
    #[cfg(all(feature = "db", not(feature = "db-sqlite"), not(feature = "db-pg")))]
    Any,
    #[cfg(all(feature = "db-sqlite", not(feature = "db-pg")))]
    Sqlite,
    #[cfg(all(feature = "db-pg", not(feature = "db-sqlite")))]
    Postgres,
}


#[cfg(all(feature = "db", not(feature = "db-sqlite"), not(feature = "db-pg")))]
pub struct Database<T>(Vec<(T, sqlx::AnyPool)>) where T: PartialEq + Send + Sync + 'static;

#[cfg(all(feature = "db", not(feature = "db-sqlite"), not(feature = "db-pg")))]
impl<T: PartialEq + Send + Sync + 'static> Database<T> {

    pub fn new() -> std::sync::Arc<tokio::sync::Mutex<Database<T>>> {
        sqlx::any::install_default_drivers();
        std::sync::Arc::new(tokio::sync::Mutex::new(Self(Vec::new())))
    }

    pub fn exists(&mut self, key: T) -> bool {
        self.0.iter().find(|item| item.0 == key).is_some()
    }

    pub fn add(&mut self, key: T, pool: sqlx::AnyPool) {
        self.0.push((key, pool));
    }

    pub fn get(&self, key: T) -> Option<&(T, sqlx::AnyPool)> {
        self.0.iter().find(|item| item.0 == key)
    }

}

#[cfg(all(feature = "db-sqlite", not(feature = "db-pg")))]
pub struct Database<T>(Vec<(T, sqlx::SqlitePool)>) where T: PartialEq + Send + Sync + 'static;

#[cfg(all(feature = "db-sqlite", not(feature = "db-pg")))]
impl<T: PartialEq + Send + Sync + 'static> Database<T> {

    pub fn new() -> std::sync::Arc<tokio::sync::Mutex<Database<T>>> {
        sqlx::sqlite::install_default_drivers();
        std::sync::Arc::new(tokio::sync::Mutex::new(Self(Vec::new())))
    }

    pub fn exists(&mut self, key: T) -> bool {
        self.0.iter().find(|item| item.0 == key).is_some()
    }

    pub fn add(&mut self, key: T, pool: sqlx::SqlitePool) {
        self.0.push((key, pool));
    }

    pub fn get(&self, key: T) -> Option<&(T, sqlx::SqlitePool)> {
        self.0.iter().find(|item| item.0 == key)
    }

}

#[cfg(all(feature = "db-pg", not(feature = "db-sqlite")))]
pub struct Database<T>(Vec<(T, sqlx::PgPool)>) where T: PartialEq + Send + Sync + 'static;

#[cfg(all(feature = "db-pg", not(feature = "db-sqlite")))]
impl<T: PartialEq + Send + Sync + 'static> Database<T> {

    pub fn new() -> std::sync::Arc<tokio::sync::Mutex<Database<T>>> {
        sqlx::any::install_default_drivers();
        std::sync::Arc::new(tokio::sync::Mutex::new(Self(Vec::new())))
    }

    pub fn exists(&mut self, key: T) -> bool {
        self.0.iter().find(|item| item.0 == key).is_some()
    }

    pub fn add(&mut self, key: T, pool: sqlx::PgPool) {
        self.0.push((key, pool));
    }

    pub fn get(&self, key: T) -> Option<&(T, sqlx::PgPool)> {
        self.0.iter().find(|item| item.0 == key)
    }

}



pub trait DatabaseDepotExt<T>
where 
    T: PartialEq + Send + Sync + 'static
{
    #[cfg(all(feature = "db", not(feature = "db-sqlite"), not(feature = "db-pg")))]
    fn database(&self, key: T) -> impl std::future::Future<Output = Result<sqlx::AnyPool, DatabaseError>> + Send;

    #[cfg(all(feature = "db-sqlite", not(feature = "db-pg")))]
    fn database(&self, key: T) -> impl std::future::Future<Output = Result<sqlx::SqlitePool, DatabaseError>> + Send;

    #[cfg(all(feature = "db-pg", not(feature = "db-sqlite")))]
    fn database(&self, key: T) -> impl std::future::Future<Output = Result<sqlx::PgPool, DatabaseError>> + Send;
}

impl<T: PartialEq + Send + Sync + 'static> DatabaseDepotExt<T> for Depot {

    /// AnyPool
    #[cfg(all(feature = "db", not(feature = "db-sqlite"), not(feature = "db-pg")))]
    fn database(&self, key: T) -> impl std::future::Future<Output = Result<sqlx::AnyPool, DatabaseError>> + Send {
        async {
            let guard = self.get_typed::<std::sync::Arc<tokio::sync::Mutex<Database<T>>>>().unwrap().lock().await;
            let conn = guard.get(key).map(|(_, c)| c.clone()).ok_or(DatabaseError::DatabasePoolNotFound)?;
            drop(guard);
            Ok(conn)
        }
    }

    /// SqlitePool
    #[cfg(all(feature = "db-sqlite", not(feature = "db-pg")))]
    fn database(&self, key: T) -> impl std::future::Future<Output = Result<sqlx::SqlitePool, DatabaseError>> + Send {
        async {
            let guard = self.get_typed::<std::sync::Arc<tokio::sync::Mutex<Database<T>>>>().unwrap().lock().await;
            let conn = guard.get(key).map(|(_, c)| c.clone()).ok_or(DatabaseError::DatabasePoolNotFound)?;
            drop(guard);
            Ok(conn)
        }
    }

    /// PgPool
    #[cfg(all(feature = "db-pg", not(feature = "db-sqlite")))]
    fn database(&self, key: T) -> impl std::future::Future<Output = Result<sqlx::PgPool, DatabaseError>> + Send {
        async {
            let guard = self.get_typed::<std::sync::Arc<tokio::sync::Mutex<Database<T>>>>().unwrap().lock().await;
            let conn = guard.get(key).map(|(_, c)| c.clone()).ok_or(DatabaseError::DatabasePoolNotFound)?;
            drop(guard);
            Ok(conn)
        }
    }

}



#[derive(Debug, thiserror::Error)]
pub enum DatabaseError {
    #[error(transparent)]
    Fmt(#[from] std::fmt::Error),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    ParseIntError(#[from] std::num::ParseIntError),
    #[error(transparent)]
    FromUtf8Error(#[from] std::string::FromUtf8Error),

    #[error(transparent)]
    SerdeJson(#[from] serde_json::Error),

    #[error(transparent)]
    SqlxError(#[from] sqlx::Error),

    #[error("database pool not found.")]
    DatabasePoolNotFound,
}