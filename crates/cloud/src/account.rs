//! Accounts, teams and projects: the workspace a signed-in person sees (Recents, Shared with me,
//! Drafts, projects, Trash, Community) and the requests behind it.
//!
//! A session token (from signing up or in) travels in [`SESSION_HEADER`]; file requests keep their
//! `Authorization` token, and with a session a file the person owns, or one their team shares,
//! opens without one.
//!
//! | Request                                   | Body → answer                          |
//! |-------------------------------------------|----------------------------------------|
//! | `POST   /api/auth/signup`                 | [`SignUp`] → [`Session`]               |
//! | `POST   /api/auth/signin`                 | [`SignIn`] → [`Session`]               |
//! | `POST   /api/auth/signout`                | → 204                                  |
//! | `GET    /api/me`                          | → [`Me`]                               |
//! | `GET    /api/me/files?view=…&q=…`         | → `[FileEntry]` ([`View`])             |
//! | `GET    /api/me/notifications`            | → `[Notification]`                     |
//! | `POST   /api/me/notifications/read`       | → 204                                  |
//! | `GET    /api/teams`                       | → `[Team]`                             |
//! | `POST   /api/teams`                       | [`CreateTeam`] → [`Team`]              |
//! | `POST   /api/teams/{id}/invites`          | `[Invite]` → [`Team`]                  |
//! | `GET    /api/teams/{id}/projects`         | → `[Project]`                          |
//! | `POST   /api/teams/{id}/projects`         | [`CreateProject`] → [`Project`]        |
//! | `GET    /api/community`                   | → `[FileEntry]`                        |
//! | `POST   /api/files/{id}/trash`, `/restore`| → [`FileEntry`] (owner)                |
//! | `POST   /api/files/{id}/publish`          | [`Publish`] → [`FileEntry`] (owner)    |
//! | `POST   /api/files/{id}/move`             | [`MoveFile`] → [`FileEntry`] (owner)   |
//! | `PUT    /api/files/{id}/thumb`            | PNG → 204 (edit)                       |
//! | `GET    /api/files/{id}/thumb`            | → PNG (view)                           |
//!
//! An upload with a session belongs to its person, in the project [`PROJECT_HEADER`] names.

use serde::{Deserialize, Serialize};

use crate::{Access, FileMeta};

pub const AUTH: &str = "/api/auth";
pub const ME: &str = "/api/me";
pub const TEAMS: &str = "/api/teams";
pub const COMMUNITY: &str = "/api/community";
/// Header carrying the session token.
pub const SESSION_HEADER: &str = "X-Session";
/// Header naming the project an upload goes into.
pub const PROJECT_HEADER: &str = "X-Project";

/// The name a device keeps the session with `server` under (empty: the web app's own origin). Each
/// server has its own, so one server's session is never read back for another.
pub fn session_key(server: &str) -> String {
    if server.is_empty() { "bezio/session".to_string() } else { format!("bezio/session@{server}") }
}

/// Shortest password accepted.
pub const MIN_PASSWORD: usize = 8;
/// Longest password accepted (hashing a huge one is a cheap way to load the server).
pub const MAX_PASSWORD: usize = 256;
/// Longest person, team or project name kept, in characters.
pub const MAX_LABEL_CHARS: usize = 80;
/// Most people invited at once.
pub const MAX_INVITES: usize = 50;
/// Largest thumbnail kept, in bytes.
pub const MAX_THUMB_BYTES: usize = 1 << 20;
/// How many avatar colours there are ([`Person::color`] is below it).
pub const AVATAR_COLORS: u8 = 8;

/// Someone as others see them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub id: String,
    pub name: String,
    /// Avatar colour, below [`AVATAR_COLORS`].
    #[serde(default)]
    pub color: u8,
}

impl Person {
    /// Up to two initials ("Daler Mustafaev" → "DM").
    pub fn initials(&self) -> String {
        initials(&self.name)
    }
}

/// The signed-in person.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    #[serde(default)]
    pub color: u8,
}

impl User {
    pub fn person(&self) -> Person {
        Person { id: self.id.clone(), name: self.name.clone(), color: self.color }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignUp {
    pub name: String,
    pub email: String,
    pub password: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignIn {
    pub email: String,
    pub password: String,
}

/// A new session: its token (kept by the app, sent in [`SESSION_HEADER`]) and who it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
    pub user: User,
}

/// What a person may do in a team.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Open the team's shared files.
    Viewer,
    /// Open and save them, add files and projects.
    #[default]
    Editor,
    /// Everything, and invite people. The team's maker.
    Owner,
}

impl Role {
    /// What the role may do with a file the team shares.
    pub fn access(self) -> Access {
        if self == Role::Viewer { Access::View } else { Access::Edit }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    pub person: Person,
    pub role: Role,
}

/// An invitation by email; the person joins when they sign up or in with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub email: String,
    #[serde(default)]
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Team {
    pub id: String,
    pub name: String,
    /// The team's address (`bezio.app/<slug>`).
    pub slug: String,
    /// The asking person's role.
    pub role: Role,
    pub members: Vec<Member>,
    /// Invitations not taken up yet.
    #[serde(default)]
    pub invites: Vec<Invite>,
    #[serde(default)]
    pub projects: Vec<Project>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateTeam {
    pub name: String,
    /// Empty: made from the name.
    #[serde(default)]
    pub slug: String,
    #[serde(default)]
    pub invites: Vec<Invite>,
}

/// A project: a named group of a team's files with the canvas new files in it start with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub team: String,
    pub name: String,
    /// The New Document preset its files start from ("Desktop", "A4"…).
    #[serde(default)]
    pub preset: String,
    /// Whether everyone on the team sees its files; otherwise only each file's owner.
    pub shared: bool,
    pub created: u64,
    /// How many files are in it (not in the trash).
    #[serde(default)]
    pub files: u64,
}

impl Eq for Project {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateProject {
    pub name: String,
    #[serde(default)]
    pub preset: String,
    #[serde(default = "yes")]
    pub shared: bool,
}

fn yes() -> bool {
    true
}

/// A file in a listing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileEntry {
    pub meta: FileMeta,
    pub owner: Person,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// When the asking person last opened it, Unix seconds (0: never).
    #[serde(default)]
    pub viewed: u64,
    /// When it went to the trash.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trashed: Option<u64>,
    /// Listed in Community: anyone may open it to view.
    #[serde(default)]
    pub public: bool,
    /// Whether it has a thumbnail (`GET …/thumb`).
    #[serde(default)]
    pub thumb: bool,
}

/// Which files a listing holds.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum View {
    /// Files the person opened, the last first.
    #[default]
    Recent,
    /// Files others shared with the person (by link, or in a team's shared projects).
    Shared,
    /// The person's own files in no project.
    Drafts,
    /// Every file the person may see in a project.
    Project(String),
    /// Every file the person may see in a team's projects.
    Team(String),
    /// The person's files in the trash.
    Trash,
}

impl View {
    /// The `view=` value.
    pub fn query(&self) -> String {
        match self {
            View::Recent => "recent".into(),
            View::Shared => "shared".into(),
            View::Drafts => "drafts".into(),
            View::Trash => "trash".into(),
            View::Project(id) => format!("project:{id}"),
            View::Team(id) => format!("team:{id}"),
        }
    }

    pub fn parse(s: &str) -> Option<View> {
        Some(match s {
            "" | "recent" => View::Recent,
            "shared" => View::Shared,
            "drafts" => View::Drafts,
            "trash" => View::Trash,
            _ => match s.split_once(':')? {
                ("project", id) if crate::valid_secret(id) => View::Project(id.into()),
                ("team", id) if crate::valid_secret(id) => View::Team(id.into()),
                _ => return None,
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Publish {
    pub public: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoveFile {
    /// The project, or none for Drafts.
    #[serde(default)]
    pub project: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notification {
    pub id: String,
    pub text: String,
    pub at: u64,
    #[serde(default)]
    pub read: bool,
    /// The file it is about, when it is about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// The signed-in person with their teams.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Me {
    pub user: User,
    pub teams: Vec<Team>,
    /// Notifications not read yet.
    #[serde(default)]
    pub unread: usize,
}

/// Up to two initials of `name`, upper case ("?" for none).
pub fn initials(name: &str) -> String {
    let mut words = name.split_whitespace().filter_map(|w| w.chars().find(|c| c.is_alphanumeric()));
    let s: String = match (words.next(), words.next_back()) {
        (Some(a), Some(b)) => [a, b].iter().collect(),
        (Some(_), None) => name.trim().chars().filter(|c| c.is_alphanumeric()).take(2).collect(),
        _ => String::new(),
    };
    if s.is_empty() { "?".into() } else { s.to_uppercase() }
}

/// `email` as kept and compared: trimmed, lower case; `None` when it isn't an address.
pub fn clean_email(email: &str) -> Option<String> {
    let e = email.trim().to_lowercase();
    let (local, domain) = e.split_once('@')?;
    let ok = !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && e.len() <= 254
        && !e.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | ',' | ';'))
        && !domain.contains('@');
    ok.then_some(e)
}

/// A person, team or project name as kept: control characters dropped, spaces collapsed, at most
/// [`MAX_LABEL_CHARS`]; `None` when nothing is left.
pub fn clean_label(name: &str) -> Option<String> {
    let s: String = name.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(MAX_LABEL_CHARS).collect();
    let s = s.trim().to_string();
    (!s.is_empty()).then_some(s)
}

/// A team address made from `name`: lower-case ASCII letters, digits and dashes ("Inexbrand Studio"
/// → "inexbrand-studio"); letters outside ASCII are transliterated where common, else dropped.
pub fn slug_of(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let mapped = translit(c);
        if mapped.is_empty() {
            if !out.ends_with('-') && !out.is_empty() {
                out.push('-');
            }
        } else {
            out.push_str(mapped);
        }
    }
    let s: String = out.trim_matches('-').chars().take(40).collect();
    s.trim_matches('-').to_string()
}

/// Whether `slug` is a team address: 2–40 of a–z, 0–9 and inner dashes.
pub fn valid_slug(slug: &str) -> bool {
    (2..=40).contains(&slug.len())
        && slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && !slug.contains("--")
}

fn translit(c: char) -> &'static str {
    const LATIN: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
    if let Some(i) = LATIN.find(c) {
        return LATIN.get(i..i + 1).unwrap_or("");
    }
    match c {
        'а' => "a",
        'б' => "b",
        'в' => "v",
        'г' => "g",
        'д' => "d",
        'е' | 'ё' | 'э' => "e",
        'ж' => "zh",
        'з' => "z",
        'и' | 'й' | 'ы' => "i",
        'к' => "k",
        'л' => "l",
        'м' => "m",
        'н' => "n",
        'о' => "o",
        'п' => "p",
        'р' => "r",
        'с' => "s",
        'т' => "t",
        'у' | 'ў' => "u",
        'ф' => "f",
        'х' => "h",
        'ц' => "ts",
        'ч' => "ch",
        'ш' => "sh",
        'щ' => "sch",
        'ю' => "yu",
        'я' => "ya",
        'қ' => "q",
        'ғ' => "g",
        'ҳ' => "h",
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => "a",
        'é' | 'è' | 'ê' | 'ë' => "e",
        'í' | 'ì' | 'î' | 'ï' => "i",
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => "o",
        'ú' | 'ù' | 'û' | 'ü' => "u",
        'ç' => "c",
        'ñ' => "n",
        'ş' => "s",
        'ğ' => "g",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_server_keeps_its_own_session() {
        // Sessions kept before there were others stay where they are.
        assert_eq!(session_key(""), "bezio/session");
        assert_ne!(session_key("https://a.example"), session_key(""));
        assert_ne!(session_key("https://a.example"), session_key("https://b.example"));
    }

    #[test]
    fn initials_emails_labels_and_slugs() {
        assert_eq!(initials("Daler Mustafaev"), "DM");
        assert_eq!(initials("  aziz "), "AZ");
        assert_eq!(initials("Сабина Каримова"), "СК");
        assert_eq!(initials(""), "?");
        assert_eq!(clean_email(" Daler@Inexbrand.COM ").as_deref(), Some("daler@inexbrand.com"));
        for bad in ["", "daler", "@x.com", "a@b", "a@.com", "a b@c.com", "a@b.com."] {
            assert_eq!(clean_email(bad), None, "{bad}");
        }
        assert_eq!(clean_label("  Brand   refresh\n2026 ").as_deref(), Some("Brand refresh 2026"));
        assert_eq!(clean_label(" \t "), None);
        assert_eq!(slug_of("Inexbrand Studio!"), "inexbrand-studio");
        assert_eq!(slug_of("Дизайн Бюро"), "dizain-byuro");
        assert!(valid_slug("inexbrand") && !valid_slug("a") && !valid_slug("-x") && !valid_slug("A-b") && !valid_slug("a--b"));
    }

    #[test]
    fn views_round_trip_through_the_query() {
        let id = "0123456789abcdef0123456789abcdef".to_string();
        for v in [View::Recent, View::Shared, View::Drafts, View::Trash, View::Project(id.clone()), View::Team(id)] {
            assert_eq!(View::parse(&v.query()), Some(v));
        }
        assert_eq!(View::parse("project:../x"), None);
        assert_eq!(View::parse("everything"), None);
    }
}
