//! Title folders in storages based on library files: a series = the parent of the season folder
//! (`Show (2020)/Season 01/…` → `Show (2020)`), a movie = the file's folder. For plugins that
//! download or move into the title folder (Search, Autopilot, Disk unification).

use std::collections::HashMap;

use kinovna_extensions::ExtResult;
use kinovna_extensions::host::{ItemInfo, LibraryHost};
use kinovna_extensions::types::ItemKind;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Folder in storage.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Folder {
    pub root_id: Uuid,
    pub path: String,
}

/// Lowercase letters without diacritics (only for comparing folder names).
fn plain(text: &str) -> String {
    text.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'ä' | 'à' | 'â' => 'a',
            'č' => 'c',
            'é' | 'ě' | 'è' | 'ê' => 'e',
            'í' => 'i',
            'ó' | 'ö' | 'ô' => 'o',
            'ř' => 'r',
            'š' => 's',
            'ú' | 'ů' | 'ü' => 'u',
            'ý' => 'y',
            'ž' => 'z',
            c => c,
        })
        .collect()
}

/// Season folder: `Season 01`, `Season.2`, `S03`, `Série 1`, `Řada 2`, `2. série`, `Staffel 4`,
/// `Saison 1`, `Temporada 2`, `Specials`, `Extras`.
pub fn is_season_dir(name: &str) -> bool {
    let n = plain(name);
    if n == "specials" || n == "extras" {
        return true;
    }
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    for prefix in [
        "season",
        "serie",
        "seria",
        "rada",
        "staffel",
        "saison",
        "temporada",
        "s",
    ] {
        if let Some(rest) = n.strip_prefix(prefix)
            && digits(rest.trim_start_matches([' ', '.', '_', '-']))
        {
            return true;
        }
    }
    // `2. série`, `2 serie`, `3. řada`
    for suffix in ["serie", "seria", "rada"] {
        if let Some(rest) = n.strip_suffix(suffix)
            && digits(rest.trim_end_matches([' ', '.']))
        {
            return true;
        }
    }
    false
}

fn parent(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..i])
}

/// Title folder by file path: for an episode the parent of the season folder (if the file is in one),
/// otherwise the file's folder.
pub fn title_dir(episode: bool, rel_path: &str) -> String {
    let dir = parent(rel_path);
    if episode && is_season_dir(dir.rsplit('/').next().unwrap_or(dir)) {
        return parent(dir).to_owned();
    }
    dir.to_owned()
}

/// Title and season folders of series in the library.
#[derive(Debug, Default, Clone)]
pub struct TitleFolders {
    /// Movie or series → title folder.
    titles: HashMap<Uuid, Folder>,
    /// (series, season) → folder containing the season's files.
    seasons: HashMap<(Uuid, u16), Folder>,
}

impl TitleFolders {
    /// Goes through all library files (in pages); for a title with files in several places
    /// the folder with the most files wins.
    pub async fn load<H: LibraryHost + ?Sized>(host: &H) -> ExtResult<Self> {
        let mut titles: HashMap<Uuid, HashMap<Folder, usize>> = HashMap::new();
        let mut seasons: HashMap<(Uuid, u16), HashMap<Folder, usize>> = HashMap::new();
        let mut after = None;
        loop {
            let page = host.library_files(None, after, 500).await?;
            let Some(last) = page.last() else { break };
            after = Some(last.file_id);
            for file in &page {
                let item = &file.info.item;
                let folder = |path: String| Folder {
                    root_id: file.root_id,
                    path,
                };
                match (item.kind, &file.info.series) {
                    (ItemKind::Episode, Some(series)) => {
                        let dir = title_dir(true, &file.rel_path);
                        if !dir.is_empty() {
                            *titles
                                .entry(series.id)
                                .or_default()
                                .entry(folder(dir))
                                .or_default() += 1;
                        }
                        if let Some(season) = item.season_number {
                            let dir = parent(&file.rel_path).to_owned();
                            if !dir.is_empty() {
                                *seasons
                                    .entry((series.id, season))
                                    .or_default()
                                    .entry(folder(dir))
                                    .or_default() += 1;
                            }
                        }
                    }
                    (ItemKind::Movie, _) => {
                        let dir = title_dir(false, &file.rel_path);
                        if !dir.is_empty() {
                            *titles
                                .entry(item.id)
                                .or_default()
                                .entry(folder(dir))
                                .or_default() += 1;
                        }
                    }
                    _ => {}
                }
            }
        }
        fn best<K: std::hash::Hash + Eq>(
            map: HashMap<K, HashMap<Folder, usize>>,
        ) -> HashMap<K, Folder> {
            map.into_iter()
                .filter_map(|(k, counts)| {
                    counts
                        .into_iter()
                        .max_by_key(|(_, n)| *n)
                        .map(|(f, _)| (k, f))
                })
                .collect()
        }
        Ok(Self {
            titles: best(titles),
            seasons: best(seasons),
        })
    }

    /// Where an item's files belong: for an episode the folder of its season (if it is in the library), otherwise the folder
    /// of the series; for a movie and a series the title folder. `None` = the title has no files in the library.
    pub fn for_item(&self, info: &ItemInfo) -> Option<Folder> {
        let item = &info.item;
        match (item.kind, &info.series) {
            (ItemKind::Episode | ItemKind::Season, Some(series)) => item
                .season_number
                .and_then(|s| self.seasons.get(&(series.id, s)))
                .or_else(|| self.titles.get(&series.id))
                .cloned(),
            _ => self.titles.get(&item.id).cloned(),
        }
    }

    /// Title folder (of a movie or series).
    pub fn title(&self, id: Uuid) -> Option<&Folder> {
        self.titles.get(&id)
    }

    pub fn is_empty(&self) -> bool {
        self.titles.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn season_dirs() {
        for n in [
            "Season 1",
            "Season 01",
            "season.05",
            "S03",
            "Série 2",
            "Serie 3",
            "Řada 2",
            "2. série",
            "3 serie",
            "Staffel 4",
            "Saison 1",
            "Temporada 2",
            "Specials",
            "Extras",
        ] {
            assert!(is_season_dir(n), "{n}");
        }
        for n in [
            "Show (2020)",
            "Seasons",
            "S",
            "Sherlock",
            "Serie",
            "Season of the Witch",
        ] {
            assert!(!is_season_dir(n), "{n}");
        }
    }

    #[test]
    fn title_dirs() {
        assert_eq!(
            title_dir(true, "TV/Show (2020)/Season 01/Show - S01E01.mkv"),
            "TV/Show (2020)"
        );
        assert_eq!(title_dir(true, "TV/Show/S02/x.mkv"), "TV/Show");
        assert_eq!(title_dir(true, "TV/Show/2. série/x.mkv"), "TV/Show");
        assert_eq!(title_dir(true, "TV/Show/x.mkv"), "TV/Show");
        assert_eq!(title_dir(true, "x.mkv"), "");
        assert_eq!(
            title_dir(false, "Movies/Film (2020)/Film.mkv"),
            "Movies/Film (2020)"
        );
        // for a movie the season folder is not searched for
        assert_eq!(title_dir(false, "Movies/S01/Film.mkv"), "Movies/S01");
    }
}
