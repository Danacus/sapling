//! The core as an async caller reaches it: one method name and its arguments,
//! whether it answers from a Worker, a native thread or this one.

use std::future::Future;

use serde::de::DeserializeOwned;
use serde_json::Value;

/// A core call that failed, as its message.
#[derive(Debug, Clone, PartialEq)]
pub struct StoreError(pub String);

pub type StoreResult<T> = Result<T, StoreError>;

pub trait Store {
    /// One `Backend` method; `args` is its argument array, and `undefined` is null.
    fn call(&self, method: &str, args: Value) -> impl Future<Output = StoreResult<Value>>;

    /// [`Self::call`], its answer read as `T`: `Option` for a row that may be
    /// missing, `()` for a method that answers nothing.
    fn ask<T: DeserializeOwned>(
        &self,
        method: &str,
        args: Value,
    ) -> impl Future<Output = StoreResult<T>> {
        async move {
            serde_json::from_value(self.call(method, args).await?)
                .map_err(|e| StoreError(format!("{method}: {e}")))
        }
    }
}
