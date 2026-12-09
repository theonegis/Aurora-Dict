//! Native desktop ownership, paths and events, independent of the UI renderer.
use crate::{lan_sync::DesktopSync, llm::LlmManager, vocabulary::DesktopVocabulary};
use aurora_core::dictionary::Dictionary;
use serde::Serialize;
use std::{
    any::{Any, TypeId},
    collections::HashMap,
    path::PathBuf,
    sync::Arc,
};
use tokio::sync::broadcast;

pub struct State<'a, T>(&'a T);
impl<T> std::ops::Deref for State<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0
    }
}
#[derive(Clone)]
pub struct AppHandle {
    inner: Arc<Host>,
}
struct Host {
    data: PathBuf,
    resources: PathBuf,
    state: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
    events: broadcast::Sender<(String, serde_json::Value)>,
}
pub struct Paths<'a>(&'a Host);
impl Paths<'_> {
    pub fn app_data_dir(&self) -> Result<PathBuf, String> {
        Ok(self.0.data.clone())
    }
    pub fn resource_dir(&self) -> Result<PathBuf, String> {
        Ok(self.0.resources.clone())
    }
}
impl AppHandle {
    pub fn new(data: PathBuf, resources: PathBuf) -> Result<Self, String> {
        std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
        let mut state: HashMap<TypeId, Box<dyn Any + Send + Sync>> = HashMap::new();
        state.insert(
            TypeId::of::<Dictionary>(),
            Box::new(Dictionary::new(
                data.join("aurora-dictionary.sqlite3"),
                Some(resources.join("resources/ecdict-sqlite-28.zip")),
            )),
        );
        let book = DesktopVocabulary::new(data.clone());
        book.prepare()?;
        state.insert(TypeId::of::<DesktopVocabulary>(), Box::new(book));
        state.insert(TypeId::of::<LlmManager>(), Box::new(LlmManager::default()));
        state.insert(
            TypeId::of::<DesktopSync>(),
            Box::new(DesktopSync::default()),
        );
        let (events, _) = broadcast::channel(512);
        Ok(Self {
            inner: Arc::new(Host {
                data,
                resources,
                state,
                events,
            }),
        })
    }
    pub fn path(&self) -> Paths<'_> {
        Paths(&self.inner)
    }
    pub fn state<T: Any + Send + Sync>(&self) -> State<'_, T> {
        self.try_state().expect("desktop service not registered")
    }
    pub fn try_state<T: Any + Send + Sync>(&self) -> Option<State<'_, T>> {
        self.inner
            .state
            .get(&TypeId::of::<T>())
            .and_then(|v| v.downcast_ref())
            .map(State)
    }
    pub fn emit(&self, name: &str, value: impl Serialize) -> Result<(), String> {
        let value = serde_json::to_value(value).map_err(|e| e.to_string())?;
        let _ = self.inner.events.send((name.into(), value));
        Ok(())
    }
    /// Notifications may outlive the view, but must not own their service host.
    pub(crate) fn weak_notifier(&self, name: &'static str) -> Arc<dyn Fn() + Send + Sync> {
        let host = Arc::downgrade(&self.inner);
        Arc::new(move || {
            if let Some(host) = host.upgrade() {
                let _ = host.events.send((name.into(), serde_json::Value::Null));
            }
        })
    }
    pub fn subscribe(&self) -> broadcast::Receiver<(String, serde_json::Value)> {
        self.inner.events.subscribe()
    }
    /// Restore the user's persisted LAN setting at application startup.
    pub async fn restore_background_services(&self) -> Result<(), String> {
        if aurora_sync::enabled(&self.inner.data) {
            crate::lan_sync::lan_sync_enable(self.clone(), self.state::<DesktopSync>(), true)
                .await?;
        }
        Ok(())
    }
}
pub mod async_runtime {
    pub use tokio::task::spawn_blocking;
    #[cfg(test)]
    pub fn block_on<F: std::future::Future>(future: F) -> F::Output {
        tokio::runtime::Runtime::new()
            .expect("async runtime")
            .block_on(future)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn enabled_sync_releases_the_service_host_on_exit() {
        let directory = tempfile::tempdir().unwrap();
        let app = AppHandle::new(
            directory.path().to_owned(),
            directory.path().join("resources"),
        )
        .unwrap();
        let weak = Arc::downgrade(&app.inner);
        crate::dispatch::invoke(&app, "lan_sync_enable", serde_json::json!({"enabled":true}))
            .await
            .unwrap();
        drop(app);
        assert!(weak.upgrade().is_none(), "LAN notifications must not retain all services after the last application handle is dropped");
    }
}
