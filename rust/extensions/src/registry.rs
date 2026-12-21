//! Extension registry. Filled at startup (composition root in the binary), then immutable.

use std::collections::{BTreeMap, HashMap};

use arc_swap::ArcSwap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tokio::sync::mpsc;

use crate::events::{DomainEvent, EventSink};
use crate::host::{AccountLink, UserSettingsCheck};
use crate::jobs::JobHandler;
use crate::links::LinkResolver;
use crate::metadata::{ExternalIdSpec, MetadataProvider};
use crate::pages::PluginPages;
use crate::parser::{NameParser, ParsedName, PluginNameParser};
use crate::playback::ResumeProvider;
use crate::settings::SettingType;
use crate::settings::{SettingDef, SettingGroup};
use crate::source::SourceProvider;
use crate::subtitle::SubtitleProvider;
use crate::tasks::{ScheduledTask, schedule_key};
use crate::transform::StreamTransform;
use crate::types::UserCtx;
use crate::ui::{HomeBlockProvider, ItemActionProvider, UiBlock};
use crate::{ExtError, ExtResult};

/// Default timeout for extension calls.
pub const DEFAULT_CALL_TIMEOUT: Duration = Duration::from_secs(10);
/// Parser from a plugin (called for every scanned file): short limit.
const PARSER_TIMEOUT: Duration = Duration::from_secs(2);

/// Calls an extension with a timeout.
pub async fn with_timeout<T>(
    limit: Duration,
    fut: impl Future<Output = ExtResult<T>>,
) -> ExtResult<T> {
    tokio::time::timeout(limit, fut)
        .await
        .unwrap_or(Err(ExtError::Timeout(limit)))
}

#[derive(Default)]
pub struct ExtensionRegistry {
    metadata: Vec<Arc<dyn MetadataProvider>>,
    external_ids: Vec<Arc<ExternalIdSpec>>,
    sources: HashMap<String, Arc<dyn SourceProvider>>,
    subtitles: Vec<Arc<dyn SubtitleProvider>>,
    resume: Vec<Arc<dyn ResumeProvider>>,
    links: Vec<Arc<dyn LinkResolver>>,
    parsers: Vec<Arc<dyn NameParser>>,
    sinks: Vec<Arc<SinkSlot>>,
    home_blocks: Vec<Arc<dyn HomeBlockProvider>>,
    item_actions: Vec<Arc<dyn ItemActionProvider>>,
    jobs: HashMap<String, Arc<dyn JobHandler>>,
    transforms: HashMap<String, Arc<dyn StreamTransform>>,
    settings: Vec<(SettingGroup, Vec<SettingDef>)>,
    tasks: Vec<Arc<dyn ScheduledTask>>,
    task_settings: Vec<SettingDef>,
    user_settings: Vec<UserSettingGroup>,
    /// Plugins added at runtime (install, enable, disable without a restart), by ID.
    plugins: ArcSwap<BTreeMap<String, Arc<PluginSlot>>>,
}

/// Extension points of one plugin loaded at runtime.
#[derive(Default, Clone)]
pub struct PluginExtensions {
    pub sinks: Vec<Arc<dyn EventSink>>,
    pub home_blocks: Vec<Arc<dyn HomeBlockProvider>>,
    pub item_actions: Vec<Arc<dyn ItemActionProvider>>,
    pub subtitles: Vec<Arc<dyn SubtitleProvider>>,
    pub resume: Vec<Arc<dyn ResumeProvider>>,
    /// Sources from services (links converted to direct ones, e.g. Webshare).
    pub links: Vec<Arc<dyn LinkResolver>>,
    pub tasks: Vec<Arc<dyn ScheduledTask>>,
    /// Server-wide settings (`plugin.<id>.*`).
    pub settings: Option<(SettingGroup, Vec<SettingDef>)>,
    pub user_settings: Option<UserSettingGroup>,
    /// Permissions for roles (use of the plugin and its own).
    pub permissions: Vec<PluginPermission>,
    /// The plugin's own pages (web UI).
    pub pages: Option<PluginPages>,
    /// Metadata source (searching and creating titles, e.g. IMDb).
    pub metadata: Vec<Arc<dyn MetadataProvider>>,
    /// External ID providers (name, links to the title).
    pub external_ids: Vec<Arc<ExternalIdSpec>>,
    /// File name parsers.
    pub parsers: Vec<Arc<dyn PluginNameParser>>,
}

struct PluginSlot {
    ext: PluginExtensions,
    sinks: Vec<Arc<SinkSlot>>,
    task_settings: Vec<SettingDef>,
}

/// Extension with an event queue: delivered gradually, in order of creation (start → progress → stop).
struct SinkSlot {
    sink: Arc<dyn EventSink>,
    queue: OnceLock<mpsc::UnboundedSender<DomainEvent>>,
}

impl SinkSlot {
    fn new(sink: Arc<dyn EventSink>) -> Arc<Self> {
        Arc::new(Self {
            sink,
            queue: OnceLock::new(),
        })
    }

    fn queue(&self) -> &mpsc::UnboundedSender<DomainEvent> {
        self.queue.get_or_init(|| {
            let (tx, mut rx) = mpsc::unbounded_channel::<DomainEvent>();
            let sink = Arc::clone(&self.sink);
            tokio::spawn(async move {
                while let Some(event) = rx.recv().await {
                    if let Err(err) =
                        with_timeout(DEFAULT_CALL_TIMEOUT, sink.on_event(&event)).await
                    {
                        tracing::warn!(sink = sink.id(), error = %err, "event sink failed");
                    }
                }
            });
            tx
        })
    }
}

/// Permission the extension offers to roles (`plugin.<id>.use` and its own, e.g. `plugin.<id>.share`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginPermission {
    pub plugin_id: String,
    pub plugin_name: String,
    /// Full key (`plugin.<id>.<permission>`).
    pub key: String,
    pub title: String,
    pub description: String,
}

/// Per-user extension settings (e.g. their own token for a tracking service). The UI renders them
/// in the user profile from the schema; `check` verifies the saved values (login to the service).
#[derive(Clone)]
pub struct UserSettingGroup {
    pub group: SettingGroup,
    pub defs: Vec<SettingDef>,
    pub check: Option<Arc<dyn UserSettingsCheck>>,
    /// Account link with a service (login by code).
    pub account: Option<Arc<dyn AccountLink>>,
}

impl ExtensionRegistry {
    pub fn builder() -> ExtensionRegistryBuilder {
        ExtensionRegistryBuilder::default()
    }

    pub fn metadata_provider(&self, id: &str) -> Option<Arc<dyn MetadataProvider>> {
        self.metadata_providers().into_iter().find(|p| p.id() == id)
    }

    /// Built-in sources (TMDB first) and sources from plugins.
    pub fn metadata_providers(&self) -> Vec<Arc<dyn MetadataProvider>> {
        self.merged(&self.metadata, |p| &p.ext.metadata)
    }

    /// External ID providers (built-in and from plugins).
    pub fn external_id_specs(&self) -> Vec<Arc<ExternalIdSpec>> {
        self.merged(&self.external_ids, |p| &p.ext.external_ids)
    }

    /// Description of an external ID provider (title link, name).
    pub fn external_id_spec(&self, provider: &str) -> Option<Arc<ExternalIdSpec>> {
        self.external_id_specs()
            .into_iter()
            .find(|s| s.provider == provider)
    }

    pub fn source(&self, kind: &str) -> Option<&Arc<dyn SourceProvider>> {
        self.sources.get(kind)
    }

    pub fn source_kinds(&self) -> impl Iterator<Item = &str> {
        self.sources.keys().map(String::as_str)
    }

    pub fn subtitle_providers(&self) -> Vec<Arc<dyn SubtitleProvider>> {
        self.merged(&self.subtitles, |p| &p.ext.subtitles)
    }

    /// Extension that knows partially watched positions (continuing from another device).
    pub fn resume_providers(&self) -> Vec<Arc<dyn ResumeProvider>> {
        self.merged(&self.resume, |p| &p.ext.resume)
    }

    /// Extension with sources from services (tabs in adding files).
    pub fn link_resolvers(&self) -> Vec<Arc<dyn LinkResolver>> {
        self.merged(&self.links, |p| &p.ext.links)
    }

    /// Extension that supports the source kind `source` (`webshare`).
    pub fn link_resolver(&self, source: &str) -> Option<Arc<dyn LinkResolver>> {
        self.link_resolvers()
            .into_iter()
            .find(|r| r.sources().iter().any(|s| s.id == source))
    }

    pub fn item_action_providers(&self) -> Vec<Arc<dyn ItemActionProvider>> {
        self.merged(&self.item_actions, |p| &p.ext.item_actions)
    }

    pub fn job_handler(&self, kind: &str) -> Option<&Arc<dyn JobHandler>> {
        self.jobs.get(kind)
    }

    pub fn job_handlers(&self) -> impl Iterator<Item = &Arc<dyn JobHandler>> {
        self.jobs.values()
    }

    pub fn transform(&self, id: &str) -> Option<&Arc<dyn StreamTransform>> {
        self.transforms.get(id)
    }

    pub fn transforms(&self) -> impl Iterator<Item = &Arc<dyn StreamTransform>> {
        self.transforms.values()
    }

    /// Setting groups supplied by extensions (keys `plugin.<id>.*`).
    /// Extension settings for the server settings registry (built-in and plugins).
    pub fn settings(&self) -> Vec<(SettingGroup, Vec<SettingDef>)> {
        let plugins = self.plugins.load();
        let mut out = self.settings.clone();
        for slot in plugins.values() {
            out.extend(slot.ext.settings.clone());
            if !slot.task_settings.is_empty() {
                out.push((tasks_group(), slot.task_settings.clone()));
            }
        }
        out
    }

    /// Parser chain by priority: the first one that returns `Some` wins.
    /// Title, year, season and episode from the file path: built-in and plugin parsers by
    /// priority (higher first), the first result wins. A plugin that does not respond in time is skipped.
    pub async fn parse_name(&self, path: &str) -> Option<ParsedName> {
        let mut plugins = self.merged(&[], |p| &p.ext.parsers);
        plugins.sort_by_key(|p| std::cmp::Reverse(p.priority()));
        let mut builtin = self.parsers.iter().peekable();
        for plugin in plugins {
            // built-in parsers with a higher priority than a plugin take precedence
            while let Some(b) = builtin.next_if(|b| b.priority() > plugin.priority()) {
                if let Some(parsed) = b.parse(path) {
                    return Some(parsed);
                }
            }
            match with_timeout(PARSER_TIMEOUT, plugin.parse(path)).await {
                Ok(Some(parsed)) => return Some(parsed),
                Ok(None) => {}
                Err(err) => {
                    tracing::debug!(parser = plugin.id(), error = %err, "plugin parser failed")
                }
            }
        }
        builtin.find_map(|b| b.parse(path))
    }

    /// Home screen blocks from extensions (the core merges them with its own via [`collect_home_blocks`]).
    pub async fn home_blocks(&self, ctx: &UserCtx) -> Vec<UiBlock> {
        collect_home_blocks(&self.home_blocks, ctx).await
    }

    pub fn home_block_providers(&self) -> Vec<Arc<dyn HomeBlockProvider>> {
        self.home_block_providers_where(|_| true)
    }

    /// Rows, built-in and from plugins, that `allow(plugin_id)` permits (user permission).
    pub fn home_block_providers_where(
        &self,
        allow: impl Fn(&str) -> bool,
    ) -> Vec<Arc<dyn HomeBlockProvider>> {
        let mut out = self.merged_where(&self.home_blocks, |p| &p.ext.home_blocks, allow);
        out.sort_by_key(|p| p.order());
        out
    }

    /// Actions, built-in and from plugins, that `allow(plugin_id)` permits.
    pub fn item_action_providers_where(
        &self,
        allow: impl Fn(&str) -> bool,
    ) -> Vec<Arc<dyn ItemActionProvider>> {
        self.merged_where(&self.item_actions, |p| &p.ext.item_actions, allow)
    }

    fn merged_where<T: ?Sized>(
        &self,
        builtin: &[Arc<T>],
        of: impl Fn(&PluginSlot) -> &Vec<Arc<T>>,
        allow: impl Fn(&str) -> bool,
    ) -> Vec<Arc<T>> {
        let plugins = self.plugins.load();
        builtin
            .iter()
            .cloned()
            .chain(
                plugins
                    .iter()
                    .filter(|(id, _)| allow(id))
                    .flat_map(|(_, p)| of(p).iter().cloned()),
            )
            .collect()
    }

    pub fn scheduled_tasks(&self) -> Vec<Arc<dyn ScheduledTask>> {
        self.merged(&self.tasks, |p| &p.ext.tasks)
    }

    /// Delivers the event to all subscribers asynchronously, without blocking the original operation.
    pub fn dispatch(&self, event: &DomainEvent) {
        let kind = event.kind();
        let plugins = self.plugins.load();
        let slots = self
            .sinks
            .iter()
            .chain(plugins.values().flat_map(|p| p.sinks.iter()));
        for slot in slots {
            let subs = slot.sink.subscribes();
            if !subs.is_empty() && !subs.contains(&kind) {
                continue;
            }
            // the extension's own changes are not returned to it
            if event.origin.as_deref() == Some(slot.sink.id()) {
                continue;
            }
            let _ = slot.queue().send(event.clone());
        }
    }

    /// Permissions offered by running plugins.
    pub fn plugin_permissions(&self) -> Vec<PluginPermission> {
        let plugins = self.plugins.load();
        plugins
            .values()
            .flat_map(|p| p.ext.permissions.iter().cloned())
            .collect()
    }

    /// Pages of running plugins (plugin ID → pages), sorted by ID.
    pub fn plugin_pages(&self) -> Vec<(String, PluginPages)> {
        let plugins = self.plugins.load();
        let mut out: Vec<_> = plugins
            .iter()
            .filter_map(|(id, p)| p.ext.pages.clone().map(|pages| (id.clone(), pages)))
            .collect();
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Pages of one plugin (`None` = not running or has no pages).
    pub fn pages_of(&self, plugin_id: &str) -> Option<PluginPages> {
        self.plugins.load().get(plugin_id)?.ext.pages.clone()
    }

    /// ID of the plugin the setting group / provider comes from (`plugin.<id>` → `id`).
    pub fn plugin_of_group(group_id: &str) -> Option<&str> {
        group_id.strip_prefix("plugin.")
    }

    pub fn user_settings(&self) -> Vec<UserSettingGroup> {
        let plugins = self.plugins.load();
        let mut out = self.user_settings.clone();
        out.extend(plugins.values().filter_map(|p| p.ext.user_settings.clone()));
        out
    }

    fn merged<T: ?Sized>(
        &self,
        builtin: &[Arc<T>],
        of: impl Fn(&PluginSlot) -> &Vec<Arc<T>>,
    ) -> Vec<Arc<T>> {
        let plugins = self.plugins.load();
        builtin
            .iter()
            .cloned()
            .chain(plugins.values().flat_map(|p| of(p).iter().cloned()))
            .collect()
    }

    /// Adds or replaces a plugin (install, enable, update). Events start being
    /// delivered to it immediately; the queue of the previous version drains and ends.
    pub fn set_plugin(&self, id: &str, ext: PluginExtensions) {
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        let task_settings = ext
            .tasks
            .iter()
            .map(|t| task_setting(t.as_ref(), leak))
            .collect();
        let slot = Arc::new(PluginSlot {
            sinks: ext.sinks.iter().cloned().map(SinkSlot::new).collect(),
            task_settings,
            ext,
        });
        self.plugins.rcu(|current| {
            let mut next = (**current).clone();
            next.insert(id.to_owned(), Arc::clone(&slot));
            next
        });
    }

    /// Removes a plugin (disable, uninstall).
    pub fn remove_plugin(&self, id: &str) -> bool {
        let existed = self.plugins.load().contains_key(id);
        self.plugins.rcu(|current| {
            let mut next = (**current).clone();
            next.remove(id);
            next
        });
        existed
    }

    /// IDs of loaded plugins.
    pub fn plugin_ids(&self) -> Vec<String> {
        self.plugins.load().keys().cloned().collect()
    }
}

/// Core group `tasks` that the extension task schedules belong to (the registry does not duplicate it).
fn tasks_group() -> SettingGroup {
    SettingGroup {
        id: "tasks",
        title: "Scheduled tasks",
        description: "",
        order: 65,
    }
}

/// Settings with an extension task schedule (`tasks.<id>`).
fn task_setting(task: &dyn ScheduledTask, leak: impl Fn(String) -> &'static str) -> SettingDef {
    SettingDef {
        key: leak(schedule_key(task.id())),
        group: "tasks",
        title: leak(format!("{} – schedule", task.name())),
        description: "Cron expression. Empty = manual only.",
        ty: SettingType::Cron,
        default: serde_json::Value::String(task.default_schedule().to_owned()),
        secret: false,
        section: None,
        labels: &[],
        visible_if: None,
    }
}

/// Blocks from providers in the `order` order. An error or timeout of one provider omits only its
/// blocks, never the whole home screen (docs/rozsiritelnost-pluginy.md, ch. 2).
pub async fn collect_home_blocks(
    providers: &[Arc<dyn HomeBlockProvider>],
    ctx: &UserCtx,
) -> Vec<UiBlock> {
    let mut sorted: Vec<&Arc<dyn HomeBlockProvider>> = providers.iter().collect();
    sorted.sort_by_key(|p| p.order());
    // providers run concurrently, the result stays in the `order` order
    let results = futures_util::future::join_all(
        sorted
            .iter()
            .map(|p| with_timeout(DEFAULT_CALL_TIMEOUT, p.blocks(ctx))),
    )
    .await;
    let mut blocks = Vec::new();
    for (provider, result) in sorted.iter().zip(results) {
        match result {
            Ok(mut b) => blocks.append(&mut b),
            Err(err) => {
                tracing::warn!(provider = provider.id(), error = %err, "home block provider failed")
            }
        }
    }
    blocks
}

#[derive(Default)]
pub struct ExtensionRegistryBuilder {
    inner: ExtensionRegistry,
}

impl ExtensionRegistryBuilder {
    pub fn external_id(mut self, spec: ExternalIdSpec) -> Self {
        self.inner.external_ids.push(Arc::new(spec));
        self
    }

    pub fn metadata(mut self, provider: Arc<dyn MetadataProvider>) -> Self {
        self.inner.metadata.push(provider);
        self
    }

    pub fn source(mut self, provider: Arc<dyn SourceProvider>) -> Self {
        self.inner
            .sources
            .insert(provider.kind().to_owned(), provider);
        self
    }

    pub fn resume(mut self, provider: Arc<dyn ResumeProvider>) -> Self {
        self.inner.resume.push(provider);
        self
    }

    pub fn subtitles(mut self, provider: Arc<dyn SubtitleProvider>) -> Self {
        self.inner.subtitles.push(provider);
        self
    }

    pub fn parser(mut self, parser: Arc<dyn NameParser>) -> Self {
        self.inner.parsers.push(parser);
        self
    }

    pub fn event_sink(mut self, sink: Arc<dyn EventSink>) -> Self {
        self.inner.sinks.push(SinkSlot::new(sink));
        self
    }

    /// Per-user settings. Keys must lie in the `plugin.<id>.` namespace.
    pub fn user_settings(
        mut self,
        group: SettingGroup,
        defs: Vec<SettingDef>,
        check: Option<Arc<dyn UserSettingsCheck>>,
    ) -> Self {
        let prefix = format!("{}.", group.id);
        assert!(
            group.id.starts_with("plugin."),
            "extension user setting group must be plugin.<id>"
        );
        assert!(
            defs.iter()
                .all(|d| d.key.starts_with(&prefix) && d.group == group.id),
            "extension user settings must live in {prefix}*"
        );
        self.inner.user_settings.push(UserSettingGroup {
            group,
            defs,
            check,
            account: None,
        });
        self
    }

    pub fn home_blocks(mut self, provider: Arc<dyn HomeBlockProvider>) -> Self {
        self.inner.home_blocks.push(provider);
        self
    }

    pub fn item_actions(mut self, provider: Arc<dyn ItemActionProvider>) -> Self {
        self.inner.item_actions.push(provider);
        self
    }

    pub fn job(mut self, handler: Arc<dyn JobHandler>) -> Self {
        self.inner.jobs.insert(handler.kind().to_owned(), handler);
        self
    }

    pub fn transform(mut self, transform: Arc<dyn StreamTransform>) -> Self {
        self.inner
            .transforms
            .insert(transform.id().to_owned(), transform);
        self
    }

    /// Extension settings. Keys must lie in the `plugin.<id>.` namespace.
    pub fn settings(mut self, group: SettingGroup, defs: Vec<SettingDef>) -> Self {
        let prefix = format!("{}.", group.id);
        assert!(
            group.id.starts_with("plugin."),
            "extension setting group must be plugin.<id>"
        );
        assert!(
            defs.iter()
                .all(|d| d.key.starts_with(&prefix) && d.group == group.id),
            "extension settings must live in {prefix}*"
        );
        self.inner.settings.push((group, defs));
        self
    }

    /// Scheduled job; the plan is passed in settings (`tasks.<id>`, group `tasks`).
    pub fn task(mut self, task: Arc<dyn ScheduledTask>) -> Self {
        assert!(
            task.id().starts_with("plugin."),
            "extension task id must be plugin.<id>.<task>"
        );
        // the settings registry keeps the keys for the whole runtime
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        self.inner
            .task_settings
            .push(task_setting(task.as_ref(), leak));
        self.inner.tasks.push(task);
        self
    }

    pub fn build(mut self) -> ExtensionRegistry {
        self.inner
            .parsers
            .sort_by_key(|p| std::cmp::Reverse(p.priority()));
        self.inner.home_blocks.sort_by_key(|p| p.order());
        if !self.inner.task_settings.is_empty() {
            // schedules belong to the core group `tasks`; the settings registry does not duplicate the group
            let defs = std::mem::take(&mut self.inner.task_settings);
            self.inner.settings.push((tasks_group(), defs));
        }
        self.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::async_trait;
    use crate::types::Role;
    use crate::ui::UiBlockBody;

    struct FixedParser(i32, Option<&'static str>);

    impl NameParser for FixedParser {
        fn id(&self) -> &str {
            "fixed"
        }
        fn priority(&self) -> i32 {
            self.0
        }
        fn parse(&self, _path: &str) -> Option<ParsedName> {
            self.1.map(|t| ParsedName {
                title: t.into(),
                ..Default::default()
            })
        }
    }

    #[tokio::test]
    async fn parsers_chain_by_priority() {
        let registry = ExtensionRegistry::builder()
            .parser(Arc::new(FixedParser(0, Some("low"))))
            .parser(Arc::new(FixedParser(10, None)))
            .parser(Arc::new(FixedParser(5, Some("mid"))))
            .build();
        assert_eq!(registry.parse_name("x.mkv").await.unwrap().title, "mid");

        // the plugin parser is ordered by priority among the built-in ones
        let plugin = |priority, title| PluginExtensions {
            parsers: vec![Arc::new(RemoteParser(priority, title)) as Arc<dyn PluginNameParser>],
            ..PluginExtensions::default()
        };
        registry.set_plugin("anime", plugin(7, Some("plugin")));
        assert_eq!(registry.parse_name("x.mkv").await.unwrap().title, "plugin");
        registry.set_plugin("anime", plugin(7, None));
        assert_eq!(registry.parse_name("x.mkv").await.unwrap().title, "mid");
        registry.set_plugin("anime", plugin(-1, Some("plugin")));
        assert_eq!(registry.parse_name("x.mkv").await.unwrap().title, "mid");
    }

    struct RemoteParser(i32, Option<&'static str>);

    #[async_trait]
    impl PluginNameParser for RemoteParser {
        fn id(&self) -> &str {
            "remote"
        }
        fn priority(&self) -> i32 {
            self.0
        }
        async fn parse(&self, _path: &str) -> ExtResult<Option<ParsedName>> {
            Ok(self.1.map(|t| ParsedName {
                title: t.into(),
                ..ParsedName::default()
            }))
        }
    }

    struct Blocks(&'static str, i32, bool);

    #[async_trait]
    impl HomeBlockProvider for Blocks {
        fn id(&self) -> &str {
            self.0
        }
        fn order(&self) -> i32 {
            self.1
        }
        async fn blocks(&self, _ctx: &UserCtx) -> ExtResult<Vec<UiBlock>> {
            if self.2 {
                return Err(ExtError::Other("boom".into()));
            }
            Ok(vec![UiBlock {
                id: self.0.into(),
                body: UiBlockBody::Notice {
                    title: None,
                    text: String::new(),
                },
            }])
        }
    }

    #[tokio::test]
    async fn failing_home_provider_is_skipped() {
        let registry = ExtensionRegistry::builder()
            .home_blocks(Arc::new(Blocks("b", 2, false)))
            .home_blocks(Arc::new(Blocks("broken", 1, true)))
            .home_blocks(Arc::new(Blocks("a", 0, false)))
            .build();
        let ctx = UserCtx {
            user_id: uuid::Uuid::nil(),
            role: Role::User,
            permissions: Vec::new(),
            device_id: None,
            lang: None,
        };
        let ids: Vec<_> = registry
            .home_blocks(&ctx)
            .await
            .into_iter()
            .map(|b| b.id)
            .collect();
        assert_eq!(ids, ["a", "b"]);
    }

    #[tokio::test]
    async fn timeout_is_reported() {
        let res: ExtResult<()> = with_timeout(Duration::from_millis(10), async {
            tokio::time::sleep(Duration::from_secs(5)).await;
            Ok(())
        })
        .await;
        assert!(matches!(res, Err(ExtError::Timeout(_))));
    }
}
