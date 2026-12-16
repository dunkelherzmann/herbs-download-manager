//! Sign-ins for links that need a login (SPECIFICATION.md §9.1): a user name and password a server asked for, and the
//! cookies and referer a browser page gave its links, per site. They're kept in memory until the app quits and never
//! written to disk: passwords belong to the system's password manager (enhancements.md, 2026-12-04). Android keeps
//! its pages' cookies itself, under a key of the phone's keystore, and hands them back here as it starts (Part III).

use std::collections::HashMap;
use std::sync::Mutex;

/// One site's sign-in, readable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SignIn {
    /// A host name ("example.com"); it also covers the host's subdomains ("files.example.com").
    pub site: String,
    pub user: String,
    pub password: String,
    /// A `Cookie` header's value ("session=abc; theme=dark").
    pub cookies: String,
    /// The page a link must come from, for servers that check.
    pub referer: String,
}

impl SignIn {
    pub fn covers(&self, host: &str) -> bool {
        covers(&self.site, host)
    }
}

/// Whether a sign-in for `site` applies to links on `host`.
pub fn covers(site: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == site || host.ends_with(&format!(".{site}"))
}

/// The site a link or a typed site belongs to: its host, lowercase, without "www.".
pub fn site_of(text: &str) -> String {
    let t = text.trim();
    let host = reqwest::Url::parse(t)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| t.split(['/', ':']).next().unwrap_or("").to_string());
    let host = host.to_ascii_lowercase();
    host.strip_prefix("www.").map(str::to_string).unwrap_or(host)
}

/// What a download finds for a host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    Found(SignIn),
    None,
}

/// This session's sign-ins, by site.
#[derive(Default)]
pub struct Vault {
    session: Mutex<HashMap<String, SignIn>>,
}

// Never prints a password or a cookie.
impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault").field("sites", &self.session.lock().unwrap().len()).finish_non_exhaustive()
    }
}

impl Vault {
    /// Uses a sign-in until the app quits (replacing one for the same site).
    pub fn remember_for_session(&self, mut sign_in: SignIn) {
        sign_in.site = site_of(&sign_in.site);
        self.session.lock().unwrap().insert(sign_in.site.clone(), sign_in);
    }

    /// The sign-in for a link's host: the one for the closest site.
    pub fn for_host(&self, host: &str) -> Lookup {
        let session = self.session.lock().unwrap();
        match session.keys().filter(|s| covers(s, host)).max_by_key(|s| s.len()) {
            Some(site) => Lookup::Found(session[site].clone()),
            None => Lookup::None,
        }
    }

    /// Every site's cookies and referer this session, by site, without user names or passwords: what Android keeps.
    pub fn cookies(&self) -> Vec<SignIn> {
        let mut out: Vec<SignIn> = self
            .session
            .lock()
            .unwrap()
            .values()
            .filter(|s| !s.cookies.is_empty())
            .map(|s| SignIn { site: s.site.clone(), cookies: s.cookies.clone(), referer: s.referer.clone(), ..Default::default() })
            .collect();
        out.sort_by(|a, b| a.site.cmp(&b.site));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign_in(site: &str, password: &str, cookies: &str) -> SignIn {
        SignIn { site: site.into(), user: "herb".into(), password: password.into(), cookies: cookies.into(), referer: "https://example.com/".into() }
    }

    #[test]
    fn a_sign_in_covers_its_site_and_subdomains_the_closest_one_winning() {
        let v = Vault::default();
        assert_eq!(v.for_host("example.com"), Lookup::None);
        v.remember_for_session(sign_in("https://www.Example.com/files/a.zip", "outer", ""));
        v.remember_for_session(sign_in("files.example.com", "inner", ""));
        let Lookup::Found(found) = v.for_host("files.example.com") else { panic!() };
        assert_eq!(found.password, "inner");
        let Lookup::Found(found) = v.for_host("www.example.com") else { panic!() };
        assert_eq!((found.site.as_str(), found.password.as_str()), ("example.com", "outer"));
        assert_eq!(v.for_host("example.org"), Lookup::None);
        assert_eq!(v.for_host("notexample.com"), Lookup::None);
        v.remember_for_session(sign_in("example.com", "again", ""));
        let Lookup::Found(found) = v.for_host("example.com") else { panic!() };
        assert_eq!(found.password, "again", "a newer one for the same site replaces it");
    }

    #[test]
    fn cookies_are_listed_without_user_names_or_passwords() {
        let v = Vault::default();
        v.remember_for_session(sign_in("b.example", "pw", "s=2"));
        v.remember_for_session(sign_in("a.example", "pw", "s=1"));
        v.remember_for_session(sign_in("ftp.example", "pw", ""));
        let kept = v.cookies();
        assert_eq!(kept.iter().map(|s| (s.site.as_str(), s.cookies.as_str())).collect::<Vec<_>>(), [("a.example", "s=1"), ("b.example", "s=2")]);
        assert!(kept.iter().all(|s| s.user.is_empty() && s.password.is_empty() && s.referer == "https://example.com/"));
    }
}
