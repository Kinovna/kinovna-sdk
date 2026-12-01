//! Library with an in-memory index for bulk synchronization: the index of titles and external IDs is
//! loaded in a single call (`host.library.index`), searching for titles, episodes and watch state is served
//! from memory and only the changes are sent to the server. Without the index, synchronizing thousands of records would make
//! thousands of queries to the server (and the database).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use kinovna_extensions::ExtResult;
use kinovna_extensions::async_trait;
use kinovna_extensions::host::{IndexedItem, ItemInfo, ItemProgress, LibraryHost, WatchedItem};
use kinovna_extensions::types::{ItemKind, ItemRef};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Default)]
struct State {
    /// (kind, provider, ID) → item
    by_external: HashMap<(ItemKind, String, String), Uuid>,
    kinds: HashMap<Uuid, ItemKind>,
    /// watched items of users (loaded on the first query)
    watched: HashMap<Uuid, HashSet<Uuid>>,
}

/// Episode of a series: season, number range, item.
type EpisodeRange = (u16, u16, u16, Uuid);

/// `LibraryHost` with an in-memory index; other calls go to the server.
pub struct IndexedLibrary {
    inner: Arc<dyn LibraryHost>,
    episodes: HashMap<Uuid, Vec<EpisodeRange>>,
    state: Mutex<State>,
}

impl IndexedLibrary {
    /// Loads the library index.
    pub async fn load(inner: Arc<dyn LibraryHost>) -> ExtResult<Arc<Self>> {
        let items = inner.index().await?;
        Ok(Arc::new(Self::from_items(inner, items)))
    }

    fn from_items(inner: Arc<dyn LibraryHost>, items: Vec<IndexedItem>) -> Self {
        let mut state = State::default();
        let mut episodes: HashMap<Uuid, Vec<EpisodeRange>> = HashMap::new();
        for item in items {
            state.kinds.insert(item.id, item.kind);
            for (provider, id) in item.external_ids {
                state.by_external.insert((item.kind, provider, id), item.id);
            }
            if let (ItemKind::Episode, Some(series), Some(season), Some(start)) =
                (item.kind, item.series_id, item.season, item.episode)
            {
                let end = item.episode_end.unwrap_or(start).max(start);
                episodes
                    .entry(series)
                    .or_default()
                    .push((season, start, end, item.id));
            }
        }
        Self {
            inner,
            episodes,
            state: Mutex::new(state),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("library index")
    }

    async fn watched_set(&self, user_id: Uuid) -> ExtResult<()> {
        if self.state().watched.contains_key(&user_id) {
            return Ok(());
        }
        let ids: HashSet<Uuid> = self
            .inner
            .watched(user_id, None)
            .await?
            .into_iter()
            .map(|w| w.info.item.id)
            .collect();
        self.state().watched.insert(user_id, ids);
        Ok(())
    }
}

#[async_trait]
impl LibraryHost for IndexedLibrary {
    async fn item(&self, id: Uuid) -> ExtResult<Option<ItemInfo>> {
        self.inner.item(id).await
    }

    async fn find(&self, kind: ItemKind, provider: &str, id: &str) -> ExtResult<Option<Uuid>> {
        Ok(self
            .state()
            .by_external
            .get(&(kind, provider.to_owned(), id.to_owned()))
            .copied())
    }

    async fn episode(&self, series_id: Uuid, season: u16, episode: u16) -> ExtResult<Option<Uuid>> {
        Ok(self.episodes.get(&series_id).and_then(|list| {
            list.iter()
                .find(|(s, start, end, _)| *s == season && (*start..=*end).contains(&episode))
                .map(|e| e.3)
        }))
    }

    async fn watched(
        &self,
        user_id: Uuid,
        since: Option<OffsetDateTime>,
    ) -> ExtResult<Vec<WatchedItem>> {
        self.inner.watched(user_id, since).await
    }

    async fn unwatched(
        &self,
        user_id: Uuid,
        since: Option<OffsetDateTime>,
    ) -> ExtResult<Vec<WatchedItem>> {
        self.inner.unwatched(user_id, since).await
    }

    async fn in_progress(
        &self,
        user_id: Uuid,
        since: Option<OffsetDateTime>,
    ) -> ExtResult<Vec<WatchedItem>> {
        self.inner.in_progress(user_id, since).await
    }

    async fn without_external_id(
        &self,
        provider: &str,
        after: Option<Uuid>,
        limit: u32,
    ) -> ExtResult<Vec<ItemRef>> {
        self.inner.without_external_id(provider, after, limit).await
    }

    async fn index(&self) -> ExtResult<Vec<IndexedItem>> {
        self.inner.index().await
    }

    async fn is_watched(&self, user_id: Uuid, item_id: Uuid) -> ExtResult<bool> {
        self.watched_set(user_id).await?;
        Ok(self
            .state()
            .watched
            .get(&user_id)
            .is_some_and(|w| w.contains(&item_id)))
    }

    async fn progress(&self, user_id: Uuid, item_id: Uuid) -> ExtResult<Option<ItemProgress>> {
        self.inner.progress(user_id, item_id).await
    }

    async fn set_external_id(
        &self,
        origin: &str,
        item_id: Uuid,
        provider: &str,
        id: Option<&str>,
    ) -> ExtResult<()> {
        self.inner
            .set_external_id(origin, item_id, provider, id)
            .await?;
        let mut state = self.state();
        if let (Some(kind), Some(id)) = (state.kinds.get(&item_id).copied(), id) {
            state
                .by_external
                .insert((kind, provider.to_owned(), id.to_owned()), item_id);
        }
        Ok(())
    }

    async fn set_position(
        &self,
        origin: &str,
        user_id: Uuid,
        item_id: Uuid,
        position_ms: u64,
    ) -> ExtResult<()> {
        self.inner
            .set_position(origin, user_id, item_id, position_ms)
            .await
    }

    async fn set_watched(
        &self,
        origin: &str,
        user_id: Uuid,
        item_id: Uuid,
        watched: bool,
    ) -> ExtResult<()> {
        self.inner
            .set_watched(origin, user_id, item_id, watched)
            .await?;
        if let Some(set) = self.state().watched.get_mut(&user_id) {
            if watched {
                set.insert(item_id);
            } else {
                set.remove(&item_id);
            }
        }
        Ok(())
    }
}

/// Plugin library: normally the host API, during bulk synchronization (`indexed`) the library
/// with an in-memory index.
pub struct PluginLibrary {
    host: crate::Host,
    indexed: std::sync::RwLock<Option<Arc<IndexedLibrary>>>,
}

impl PluginLibrary {
    pub fn new(host: crate::Host) -> Self {
        Self {
            host,
            indexed: std::sync::RwLock::new(None),
        }
    }

    pub fn get(&self) -> Arc<dyn LibraryHost> {
        match &*self.indexed.read().expect("plugin library") {
            Some(indexed) => Arc::clone(indexed) as Arc<dyn LibraryHost>,
            None => Arc::new(self.host.clone()),
        }
    }

    /// Runs `work` with the indexed library (the index is loaded beforehand and discarded afterwards).
    pub async fn indexed<T>(
        &self,
        work: impl std::future::Future<Output = ExtResult<T>>,
    ) -> ExtResult<T> {
        let index = IndexedLibrary::load(Arc::new(self.host.clone())).await?;
        *self.indexed.write().expect("plugin library") = Some(index);
        let result = work.await;
        *self.indexed.write().expect("plugin library") = None;
        result
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    struct Empty;

    #[async_trait]
    impl LibraryHost for Empty {
        async fn item(&self, _: Uuid) -> ExtResult<Option<ItemInfo>> {
            Ok(None)
        }
        async fn find(&self, _: ItemKind, _: &str, _: &str) -> ExtResult<Option<Uuid>> {
            Ok(None)
        }
        async fn episode(&self, _: Uuid, _: u16, _: u16) -> ExtResult<Option<Uuid>> {
            Ok(None)
        }
        async fn watched(&self, _: Uuid, _: Option<OffsetDateTime>) -> ExtResult<Vec<WatchedItem>> {
            Ok(Vec::new())
        }
        async fn unwatched(
            &self,
            _: Uuid,
            _: Option<OffsetDateTime>,
        ) -> ExtResult<Vec<WatchedItem>> {
            Ok(Vec::new())
        }
        async fn is_watched(&self, _: Uuid, _: Uuid) -> ExtResult<bool> {
            Ok(false)
        }
        async fn progress(&self, _: Uuid, _: Uuid) -> ExtResult<Option<ItemProgress>> {
            Ok(None)
        }
        async fn set_external_id(
            &self,
            _: &str,
            _: Uuid,
            _: &str,
            _: Option<&str>,
        ) -> ExtResult<()> {
            Ok(())
        }
        async fn set_position(&self, _: &str, _: Uuid, _: Uuid, _: u64) -> ExtResult<()> {
            Ok(())
        }
        async fn set_watched(&self, _: &str, _: Uuid, _: Uuid, _: bool) -> ExtResult<()> {
            Ok(())
        }
    }

    fn indexed(id: Uuid, kind: ItemKind, ids: &[(&str, &str)]) -> IndexedItem {
        IndexedItem {
            id,
            kind,
            series_id: None,
            season: None,
            episode: None,
            episode_end: None,
            external_ids: ids
                .iter()
                .map(|(p, i)| ((*p).to_owned(), (*i).to_owned()))
                .collect::<BTreeMap<_, _>>(),
        }
    }

    #[tokio::test]
    async fn finds_titles_episodes_and_learns_new_ids() {
        let (movie, series, double) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let episode = IndexedItem {
            series_id: Some(series),
            season: Some(1),
            episode: Some(2),
            episode_end: Some(3),
            ..indexed(double, ItemKind::Episode, &[])
        };
        let lib = IndexedLibrary::from_items(
            Arc::new(Empty),
            vec![
                indexed(movie, ItemKind::Movie, &[("imdb", "tt1"), ("tmdb", "550")]),
                indexed(series, ItemKind::Series, &[("tvdb", "7")]),
                episode,
            ],
        );
        assert_eq!(
            lib.find(ItemKind::Movie, "tmdb", "550").await.unwrap(),
            Some(movie)
        );
        assert_eq!(
            lib.find(ItemKind::Series, "tmdb", "550").await.unwrap(),
            None
        );
        assert_eq!(lib.episode(series, 1, 3).await.unwrap(), Some(double));
        assert_eq!(lib.episode(series, 2, 3).await.unwrap(), None);
        lib.set_external_id("x", movie, "trakt", Some("432"))
            .await
            .unwrap();
        assert_eq!(
            lib.find(ItemKind::Movie, "trakt", "432").await.unwrap(),
            Some(movie)
        );
        let user = Uuid::now_v7();
        assert!(!lib.is_watched(user, movie).await.unwrap());
        lib.set_watched("x", user, movie, true).await.unwrap();
        assert!(lib.is_watched(user, movie).await.unwrap());
    }
}
