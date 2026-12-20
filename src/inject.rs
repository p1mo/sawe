//! Inject any value into the request [`Depot`](salvo::Depot).
//!
//! Generalizes [`InjectDatabase`](crate::InjectDatabase): wrap whatever the
//! handlers need in [`InjectExtension`], pass it to
//! [`Router::hoop`](salvo::Router::hoop), and read it back with
//! [`InjectDepotExt::extension`].
//!
//! ```ignore
//! let router = Router::new()
//!     .hoop(InjectExtension::new(Config::load()?))
//!     .hoop(InjectExtension::new(templates))
//!     .hoop(InjectExtension::named("admin", AdminToken::new()))
//!     .get(index);
//!
//! // `Router::inject` is shorthand for `hoop(InjectExtension::new(..))`.
//! let router = Router::new().inject(Config::load()?).get(index);
//!
//! #[handler]
//! async fn index(depot: &mut Depot) -> Result<String, InjectError> {
//!     let config = depot.extension::<Config>()?;
//!     let token = depot.extension_named::<AdminToken>("admin")?;
//!     Ok(config.name.clone())
//! }
//! ```
//!
//! The value is cloned into the depot on every request. Put anything that is
//! expensive to clone behind an [`Arc`](std::sync::Arc); `Templates::new()`,
//! `Markdown::new()` and [`Database`](crate::Database) already are.
//!
//! A value injected without a name is stored by its type, so a second value of
//! the same type replaces the first. Give it a name with
//! [`InjectExtension::named`] to keep both.
//!
//! Returning [`InjectError`] from a handler renders a 500 without naming the
//! missing type in the response.

use std::fmt;

use salvo::prelude::{
    Depot, FlowCtrl, Handler, Request, Response, Router, StatusError, Writer, async_trait,
};

/// Hoop that inserts a clone of `value` into each request's depot.
pub struct InjectExtension<T> {
    name: Option<String>,
    value: T,
}

impl<T> InjectExtension<T> {
    /// Store `value` by its type.
    pub fn new(value: T) -> Self {
        Self { name: None, value }
    }

    /// Store `value` under `name`, next to other values of the same type.
    pub fn named(name: impl Into<String>, value: T) -> Self {
        Self {
            name: Some(name.into()),
            value,
        }
    }

    /// The name given to [`named`](Self::named).
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The value that is cloned into each request.
    pub fn value(&self) -> &T {
        &self.value
    }

    /// Take the value back out.
    pub fn into_inner(self) -> T {
        self.value
    }
}

impl<T: Clone> Clone for InjectExtension<T> {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            value: self.value.clone(),
        }
    }
}

impl<T> fmt::Debug for InjectExtension<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InjectExtension")
            .field("type", &std::any::type_name::<T>())
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

#[async_trait]
impl<T> Handler for InjectExtension<T>
where
    T: Clone + Send + Sync + 'static,
{
    async fn handle(
        &self,
        _req: &mut Request,
        depot: &mut Depot,
        _res: &mut Response,
        _ctrl: &mut FlowCtrl,
    ) {
        match &self.name {
            Some(name) => {
                depot.insert(name.clone(), self.value.clone());
            }
            None => {
                depot.insert_typed(self.value.clone());
            }
        }
    }
}

/// Read injected values from the current request.
pub trait InjectDepotExt {
    /// Value injected by type, or [`InjectError::NotInjected`].
    fn extension<T>(&self) -> Result<&T, InjectError>
    where
        T: Send + Sync + 'static;

    /// Value injected with [`InjectExtension::named`], or [`InjectError::NamedNotInjected`].
    fn extension_named<T>(&self, name: &str) -> Result<&T, InjectError>
    where
        T: Send + Sync + 'static;

    /// `true` when a value of type `T` was injected by type.
    fn has_extension<T>(&self) -> bool
    where
        T: Send + Sync + 'static;
}

impl InjectDepotExt for Depot {
    fn extension<T>(&self) -> Result<&T, InjectError>
    where
        T: Send + Sync + 'static,
    {
        self.get_typed::<T>().map_err(|_| InjectError::NotInjected {
            type_name: std::any::type_name::<T>(),
        })
    }

    fn extension_named<T>(&self, name: &str) -> Result<&T, InjectError>
    where
        T: Send + Sync + 'static,
    {
        self.get::<T>(name)
            .map_err(|_| InjectError::NamedNotInjected {
                name: name.to_owned(),
                type_name: std::any::type_name::<T>(),
            })
    }

    fn has_extension<T>(&self) -> bool
    where
        T: Send + Sync + 'static,
    {
        self.contains_typed::<T>()
    }
}

/// `router.inject(value)` instead of `router.hoop(InjectExtension::new(value))`.
pub trait RouterInjectExt: Sized {
    /// Inject `value` by type into every request below this router.
    fn inject<T>(self, value: T) -> Self
    where
        T: Clone + Send + Sync + 'static;

    /// Inject `value` under `name` into every request below this router.
    fn inject_named<T>(self, name: impl Into<String>, value: T) -> Self
    where
        T: Clone + Send + Sync + 'static;
}

impl RouterInjectExt for Router {
    fn inject<T>(self, value: T) -> Self
    where
        T: Clone + Send + Sync + 'static,
    {
        self.hoop(InjectExtension::new(value))
    }

    fn inject_named<T>(self, name: impl Into<String>, value: T) -> Self
    where
        T: Clone + Send + Sync + 'static,
    {
        self.hoop(InjectExtension::named(name, value))
    }
}

/// A value was never injected into this request's depot.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum InjectError {
    /// No [`InjectExtension::new`] for `type_name` sits above this handler.
    #[error("extension {type_name} is not in the depot")]
    NotInjected {
        /// Rust type name of the missing value.
        type_name: &'static str,
    },

    /// No [`InjectExtension::named`] with this name and type sits above this handler.
    #[error("extension {name:?} ({type_name}) is not in the depot")]
    NamedNotInjected {
        /// Name that was requested.
        name: String,
        /// Rust type name that was requested.
        type_name: &'static str,
    },
}

#[async_trait]
impl Writer for InjectError {
    async fn write(self, _req: &mut Request, _depot: &mut Depot, res: &mut Response) {
        tracing::error!("{}", self);
        res.render(StatusError::internal_server_error().brief("extension is not configured"));
    }
}
