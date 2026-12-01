//! Metadata and image source (built-in: TMDB).

use serde::{Deserialize, Serialize};

use crate::host::SettingsView;
use crate::types::{ExternalId, ItemKind, Lang};
use crate::{ExtResult, async_trait};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchQuery {
    pub query: String,
    pub kind: ItemKind,
    pub year: Option<u16>,
    pub lang: Lang,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetadataCandidate {
    pub external_id: ExternalId,
    pub title: String,
    pub original_title: Option<String>,
    pub year: Option<u16>,
    pub overview: Option<String>,
    pub poster_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpisodeMetadata {
    pub season_number: u16,
    pub episode_number: u16,
    pub title: String,
    pub overview: Option<String>,
    pub runtime_minutes: Option<u16>,
    pub air_date: Option<String>,
    pub still_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeasonMetadata {
    pub season_number: u16,
    pub title: String,
    pub overview: Option<String>,
    pub poster_url: Option<String>,
    pub episodes: Vec<EpisodeMetadata>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemMetadata {
    pub external_id: ExternalId,
    pub kind: ItemKind,
    pub title: String,
    pub original_title: Option<String>,
    pub year: Option<u16>,
    pub overview: Option<String>,
    pub runtime_minutes: Option<u16>,
    pub genres: Vec<String>,
    /// Other identifiers (e.g. IMDb).
    pub other_ids: Vec<ExternalId>,
    /// Series only.
    pub seasons: Vec<SeasonMetadata>,
    /// Minimum viewer age by rating (CZ/SK/DE/GB/US), `None` = unknown.
    #[serde(default)]
    pub age_rating: Option<u8>,
    /// Adult content (erotica, porn).
    #[serde(default)]
    pub adult: bool,
    /// Rating (0–10) and number of votes at the provider.
    #[serde(default)]
    pub rating: Option<f32>,
    #[serde(default)]
    pub rating_votes: Option<u32>,
    /// Cast and crew (actors, direction, screenplay…), the most important first.
    #[serde(default)]
    pub credits: Vec<Credit>,
}

/// Person at a metadata provider (the same person is matched across titles by `id`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreditPerson {
    /// Person ID at the provider (TMDB person id).
    pub id: String,
    pub name: String,
    pub profile_url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CreditKind {
    /// Actor, `character` = role.
    Cast,
    /// Crew member, `job` = work (Director, Screenplay, Creator…).
    Crew,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Credit {
    pub person: CreditPerson,
    pub kind: CreditKind,
    pub character: Option<String>,
    /// Crew member's job in English per TMDB (`Director`, `Screenplay`, `Writer`, `Creator`,
    /// `Original Music Composer`, `Director of Photography`…); `None` for actors.
    pub job: Option<String>,
    /// Order within the kind (0 = most important).
    pub order: u16,
}

/// Person details (person page).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonMetadata {
    pub id: String,
    pub name: String,
    pub biography: Option<String>,
    /// `YYYY-MM-DD`
    pub birthday: Option<String>,
    pub deathday: Option<String>,
    pub place_of_birth: Option<String>,
    /// `Acting`, `Directing`, `Writing`…
    pub known_for: Option<String>,
    pub profile_url: Option<String>,
    pub imdb_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageKind {
    Poster,
    Backdrop,
    Logo,
    Still,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageRef {
    pub kind: ImageKind,
    pub url: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub lang: Option<Lang>,
}

/// Metadata source supplied by a plugin (`capabilities.metadata`). The plugin builds it via
/// [`MetadataSpec::new`] (more fields will be added without touching plugins).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[non_exhaustive]
pub struct MetadataSpec {
    /// Provider (`imdb`): title IDs there are external IDs of this provider.
    pub id: String,
    /// Name for source selection (`IMDb`).
    pub name: String,
    /// `movie`, `series`.
    pub kinds: Vec<ItemKind>,
    /// Supports texts in multiple languages: `metadata.fetch` returns a title only in the requested language (without
    /// filling in from another), the core then downloads translations for all interface languages.
    #[serde(default)]
    pub languages: bool,
    /// Knows details of cast persons (`metadata.person`, person page).
    #[serde(default)]
    pub people: bool,
}

impl MetadataSpec {
    /// Source `id` (`imdb`) with the name `name` (`IMDb`) for the kinds `kinds`.
    pub fn new(id: impl Into<String>, name: impl Into<String>, kinds: Vec<ItemKind>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kinds,
            languages: false,
            people: false,
        }
    }

    /// Texts in multiple languages (`metadata.fetch` returns only the requested language).
    pub fn with_languages(mut self) -> Self {
        self.languages = true;
        self
    }

    /// Person details (`metadata.person`).
    pub fn with_people(mut self) -> Self {
        self.people = true;
        self
    }
}

/// External ID provider known to a plugin (`capabilities.external_ids`): name
/// and links to the title at the provider. `{id}` in the template is replaced by the title ID.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[non_exhaustive]
pub struct ExternalIdSpec {
    /// `csfd`, `trakt`… (lowercase letters, digits, `-`, `_`).
    pub provider: String,
    /// Display name (`ČSFD`).
    #[serde(default)]
    pub name: String,
    /// Link to a movie (`https://www.csfd.cz/film/{id}/`).
    #[serde(default)]
    pub movie_url: Option<String>,
    /// Link to a series, season (`None` = same as movie).
    #[serde(default)]
    pub series_url: Option<String>,
    /// Link to an episode (`None` = same as series).
    #[serde(default)]
    pub episode_url: Option<String>,
}

impl ExternalIdSpec {
    /// Provider `provider` (`csfd`) with the name `name` (`ČSFD`).
    pub fn new(provider: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            name: name.into(),
            ..Self::default()
        }
    }

    /// Link to a movie (`{id}` = title ID).
    pub fn movie_url(mut self, template: impl Into<String>) -> Self {
        self.movie_url = Some(template.into());
        self
    }

    /// Link to a series and season.
    pub fn series_url(mut self, template: impl Into<String>) -> Self {
        self.series_url = Some(template.into());
        self
    }

    /// Link to an episode.
    pub fn episode_url(mut self, template: impl Into<String>) -> Self {
        self.episode_url = Some(template.into());
        self
    }

    /// Link to a title of kind `kind` (`movie`, `series`, `season`, `episode`).
    pub fn url(&self, kind: &str, id: &str) -> Option<String> {
        let template = match kind {
            "episode" => self
                .episode_url
                .as_ref()
                .or(self.series_url.as_ref())
                .or(self.movie_url.as_ref()),
            "series" | "season" => self.series_url.as_ref().or(self.movie_url.as_ref()),
            _ => self.movie_url.as_ref(),
        }?;
        Some(template.replace("{id}", id))
    }
}

#[async_trait]
pub trait MetadataProvider: Send + Sync {
    /// Stable identifier, e.g. `tmdb`.
    fn id(&self) -> &str;
    /// Name for source selection in the administration.
    fn name(&self) -> &str {
        self.id()
    }
    fn supports(&self) -> &[ItemKind];
    /// Texts in multiple languages (`fetch_exact` per language): the core downloads translations for all
    /// interface languages. `false` = texts in only one language, translations are not downloaded.
    fn per_language(&self) -> bool {
        false
    }
    async fn search(&self, q: &SearchQuery) -> ExtResult<Vec<MetadataCandidate>>;
    async fn fetch(&self, id: &ExternalId, lang: &Lang) -> ExtResult<ItemMetadata>;
    /// Metadata only in language `lang`, without filling in from a fallback language (per-language translations;
    /// the fallback chain is then handled by the core). Default implementation = `fetch`.
    async fn fetch_exact(&self, id: &ExternalId, lang: &Lang) -> ExtResult<ItemMetadata> {
        self.fetch(id, lang).await
    }
    async fn images(&self, id: &ExternalId) -> ExtResult<Vec<ImageRef>>;
    /// Person details in language `lang` (empty biography = the provider does not have it in that language).
    async fn person(&self, _id: &str, _lang: &Lang) -> ExtResult<PersonMetadata> {
        Err(crate::ExtError::Unsupported(
            "provider has no people".into(),
        ))
    }
    /// Configuration verification (token, API availability) over the given settings, which may not
    /// be saved yet (first-run wizard, "Verify" button). Returns a description of the result.
    async fn check(&self, settings: &dyn SettingsView) -> ExtResult<String>;
}

#[cfg(test)]
mod tests {
    use super::ExternalIdSpec;

    #[test]
    fn external_id_link_falls_back_from_episode_to_series_to_movie() {
        let spec = ExternalIdSpec::new("csfd", "ČSFD").movie_url("https://x.cz/film/{id}/");
        assert_eq!(
            spec.url("movie", "42").as_deref(),
            Some("https://x.cz/film/42/")
        );
        assert_eq!(
            spec.url("episode", "7").as_deref(),
            Some("https://x.cz/film/7/")
        );
        let spec = spec.series_url("https://x.cz/serial/{id}/");
        assert_eq!(
            spec.url("season", "9").as_deref(),
            Some("https://x.cz/serial/9/")
        );
        assert_eq!(
            spec.url("episode", "9").as_deref(),
            Some("https://x.cz/serial/9/")
        );
        assert_eq!(ExternalIdSpec::new("a", "A").url("movie", "1"), None);
    }
}
