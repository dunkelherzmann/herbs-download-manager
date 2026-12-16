//! Categories (SPECIFICATION.md Part I §21): which group a download belongs to, by its website first and then its
//! file type, and the folder a finished file moves into (S31, S32). The sidebar's groups are these.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::format::FileKind;
use crate::language::text;

/// The six categories every list starts with, in the sidebar's order (dunkelherzmann's).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Builtin {
    Music,
    Videos,
    Pictures,
    Documents,
    Programs,
    Archives,
}

impl Builtin {
    pub const ALL: [Builtin; 6] = [Builtin::Music, Builtin::Videos, Builtin::Pictures, Builtin::Documents, Builtin::Programs, Builtin::Archives];

    /// The file-type group its types start from.
    pub fn kind(self) -> FileKind {
        match self {
            Builtin::Music => FileKind::Music,
            Builtin::Videos => FileKind::Video,
            Builtin::Pictures => FileKind::Pictures,
            Builtin::Documents => FileKind::Documents,
            Builtin::Programs => FileKind::Programs,
            Builtin::Archives => FileKind::Compressed,
        }
    }

    /// Its name in the language shown.
    pub fn name(self) -> String {
        text(match self {
            Builtin::Music => "category.music",
            Builtin::Videos => "category.videos",
            Builtin::Pictures => "category.pictures",
            Builtin::Documents => "category.documents",
            Builtin::Programs => "category.programs",
            Builtin::Archives => "category.archives",
        })
    }

    /// As the window's layout file keeps it.
    fn key(self) -> &'static str {
        match self {
            Builtin::Music => "music",
            Builtin::Videos => "videos",
            Builtin::Pictures => "pictures",
            Builtin::Documents => "documents",
            Builtin::Programs => "programs",
            Builtin::Archives => "archives",
        }
    }
}

/// Which category a download is in: a built-in one, one of the user's own by name, or Other.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Id {
    Builtin(Builtin),
    Own(String),
    Other,
}

impl Id {
    /// A line of text for the window's layout file: `music`, `own:Courses`, `other`.
    pub fn key(&self) -> String {
        match self {
            Id::Builtin(b) => b.key().to_string(),
            Id::Own(name) => format!("own:{name}"),
            Id::Other => "other".to_string(),
        }
    }

    pub fn from_key(key: &str) -> Option<Id> {
        if key == "other" {
            return Some(Id::Other);
        }
        if let Some(name) = key.strip_prefix("own:") {
            return (!name.trim().is_empty()).then(|| Id::Own(name.to_string()));
        }
        Builtin::ALL.into_iter().find(|b| b.key() == key).map(Id::Builtin)
    }

    /// Its name in the language shown ("Other" for Other).
    pub fn name(&self) -> String {
        match self {
            Id::Builtin(b) => b.name(),
            Id::Own(name) => name.clone(),
            Id::Other => text("category.otherFiles"),
        }
    }
}

/// One category (S32): kept in `settings.json`, a built-in one by its key so its name follows the language.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Category {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub builtin: Option<Builtin>,
    /// One's own category's name; empty for a built-in one.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Where its finished files go; `None` is a folder named after it in S1's folder.
    pub folder: Option<String>,
    /// File types, lower case, without the dot (`mp3`, `tar.gz`).
    pub types: Vec<String>,
    /// Websites as kept (`example.com`, no `www.`): each covers its subdomains.
    pub sites: Vec<String>,
}

impl Category {
    /// A built-in category as it starts: its usual types, its folder named after it.
    pub fn builtin(b: Builtin) -> Category {
        Category { builtin: Some(b), types: b.kind().types().iter().map(|t| t.to_string()).collect(), ..Category::default() }
    }

    /// A new category of one's own: no types or sites yet, its folder named after it.
    pub fn own(name: &str) -> Category {
        Category { name: name.trim().to_string(), ..Category::default() }
    }

    pub fn id(&self) -> Id {
        match self.builtin {
            Some(b) => Id::Builtin(b),
            None => Id::Own(self.name.clone()),
        }
    }

    pub fn name(&self) -> String {
        self.id().name()
    }

    /// The folder its finished files go to: the one chosen, or one named after it in `save_to` (S1's folder), its
    /// name made safe as a file's is (".." or "a/b" stays one folder inside `save_to`).
    pub fn folder(&self, save_to: &Path) -> PathBuf {
        self.folder.as_deref().filter(|f| !f.trim().is_empty()).map(PathBuf::from).unwrap_or_else(|| save_to.join(crate::names::fit(save_to, &self.name())))
    }

    /// Whether a download from `site` (a host, lower case) comes here: one of its websites, or a subdomain of one.
    fn takes_site(&self, site: &str) -> bool {
        self.sites.iter().any(|s| site == s || site.ends_with(&format!(".{s}")))
    }
}

/// S31 and S32, kept in `settings.json` under `categories`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Categories {
    /// S31: a finished file moves into its category's folder.
    pub move_finished: bool,
    /// S32, in the sidebar's order (`tidied` keeps it so).
    pub list: Vec<Category>,
}

impl Default for Categories {
    fn default() -> Self {
        Categories { move_finished: true, list: Builtin::ALL.into_iter().map(Category::builtin).collect() }
    }
}

impl Categories {
    /// As the list keeps them: each built-in one once, in dunkelherzmann's order, then one's own by name (ignoring case),
    /// each name once; types and sites written as kept, each once, a file type in one category only (the first).
    pub fn tidied(self) -> Categories {
        let mut list: Vec<Category> = Vec::new();
        for b in Builtin::ALL {
            list.push(self.list.iter().find(|c| c.builtin == Some(b)).cloned().unwrap_or_else(|| Category::builtin(b)));
        }
        let mut own: Vec<Category> = Vec::new();
        for c in self.list.into_iter().filter(|c| c.builtin.is_none()) {
            let name = c.name.trim().to_string();
            if name.is_empty() || own.iter().any(|o| o.name.to_lowercase() == name.to_lowercase()) {
                continue;
            }
            own.push(Category { name, ..c });
        }
        own.sort_by_key(|c| c.name.to_lowercase());
        list.extend(own);
        let mut seen: Vec<String> = Vec::new();
        for c in &mut list {
            let types = crate::settings::file_types(&c.types.join(" "));
            c.types = types.into_iter().filter(|t| crate::settings::is_file_type(t) && !seen.contains(t)).collect();
            seen.extend(c.types.iter().cloned());
            let mut sites: Vec<String> = Vec::new();
            for s in c.sites.iter().map(|s| site(s)).filter(|s| !s.is_empty()) {
                if !sites.contains(&s) {
                    sites.push(s);
                }
            }
            c.sites = sites;
            c.folder = c.folder.take().filter(|f| !f.trim().is_empty());
        }
        Categories { move_finished: self.move_finished, list }
    }

    pub fn get(&self, id: &Id) -> Option<&Category> {
        self.list.iter().find(|c| c.id() == *id)
    }

    /// The sidebar's groups: every category in order, then Other.
    pub fn ids(&self) -> Vec<Id> {
        self.list.iter().map(Category::id).chain(std::iter::once(Id::Other)).collect()
    }

    /// Which category a download named `name` belongs to: the first whose websites include its site (`page`, the page
    /// the extension sent it from, else the link's), then the one whose types include its file type, else Other.
    pub fn of(&self, name: &str, link: &str, page: Option<&str>) -> Id {
        let host = page.filter(|p| !p.trim().is_empty()).unwrap_or(link);
        let host = reqwest::Url::parse(host).ok().and_then(|u| u.host_str().map(site)).unwrap_or_default();
        if !host.is_empty()
            && let Some(c) = self.list.iter().find(|c| c.takes_site(&host))
        {
            return c.id();
        }
        self.of_type(name)
    }

    /// The category whose types include the file type of `name` (the longest that fits: `tar.gz` before `gz`), else
    /// Other. A part of a split archive (`Film.7z.001`) goes by the archive's type.
    pub fn of_type(&self, name: &str) -> Id {
        let mut lower = name.to_lowercase();
        if let Some((rest, ext)) = lower.rsplit_once('.')
            && !ext.is_empty()
            && ext.bytes().all(|b| b.is_ascii_digit())
            && crate::unpack::is_archive(&lower)
        {
            lower = rest.to_string();
        }
        self.list
            .iter()
            .flat_map(|c| c.types.iter().map(move |t| (c, t)))
            .filter(|(_, t)| lower.ends_with(&format!(".{t}")))
            .max_by_key(|(_, t)| t.len())
            .map_or(Id::Other, |(c, _)| c.id())
    }

    /// The types of `types` another category than the one at `index` already has, each with that one's name:
    /// "mp3 and m4a are in Music too" (a file type belongs to one category).
    pub fn taken(&self, index: usize, types: &[String]) -> Vec<(String, String)> {
        types
            .iter()
            .filter_map(|t| {
                self.list.iter().enumerate().find(|(i, c)| *i != index && c.types.contains(t)).map(|(_, c)| (t.clone(), c.name()))
            })
            .collect()
    }
}

/// A site as the lists keep it (§13.1's rule): lower case, without `www.`; a whole link keeps only its site.
pub fn site(text: &str) -> String {
    crate::control::site_of(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_ones_come_first_in_order_then_ones_own_by_name() {
        let mut c = Categories::default();
        c.list.insert(0, Category::own("zines"));
        c.list.push(Category::own("Courses"));
        c.list.push(Category::own(" courses "));
        c.list.retain(|c| c.builtin != Some(Builtin::Music));
        let ids: Vec<String> = c.tidied().ids().iter().map(Id::key).collect();
        assert_eq!(ids, ["music", "videos", "pictures", "documents", "programs", "archives", "own:Courses", "own:zines", "other"]);
    }

    #[test]
    fn a_layout_key_reads_back_as_its_category() {
        for id in [Id::Builtin(Builtin::Archives), Id::Own("My Courses".into()), Id::Other] {
            assert_eq!(Id::from_key(&id.key()), Some(id));
        }
        assert_eq!(Id::from_key("own: "), None);
        assert_eq!(Id::from_key("compressed"), None);
    }
}
