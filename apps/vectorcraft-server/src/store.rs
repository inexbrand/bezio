//! The files on disk and who may do what with them.
//!
//! ```text
//! <data>/files/<id>/meta.json   name, version, times, the owner token's hash, share links (hashes)
//! <data>/files/<id>/doc.bin     the current version of the document, as the app saved it
//! ```
//!
//! Every write is atomic (a temporary file beside the target, flushed, then renamed over it), so a
//! crash leaves the old or the new version, never a mix. Tokens are kept only as SHA-256 hashes and
//! compared in constant time.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vectorcraft_cloud::account::{FileEntry, MAX_THUMB_BYTES, Role, View};
use vectorcraft_cloud::{Access, FileMeta, LinkInfo, NewLink, Uploaded, clean_name, valid_secret};

use crate::accounts::{Accounts, SharedFile, StoredTeam};

const FILES: &str = "files";
const META: &str = "meta.json";
const DOC: &str = "doc.bin";
const THUMB: &str = "thumb.png";
/// Most files a listing holds.
pub const MAX_LISTED: usize = 500;
/// Most share links one file keeps.
pub const MAX_LINKS: usize = 100;

/// What went wrong, with the HTTP status it answers with.
#[derive(Debug, PartialEq, Eq)]
pub enum StoreError {
    /// 401/404: no such file, or the token doesn't open it (the same answer, so ids can't be probed).
    NotFound,
    /// 403: the token opens the file but may not do this.
    Forbidden(&'static str),
    /// 409: the save is based on an older version than the cloud's.
    Stale {
        current: u64,
    },
    /// 400 / 413: the request itself is wrong.
    Invalid(String),
    TooLarge,
    /// 500: the disk failed.
    Io(String),
    /// 401: sign in (again).
    Unauthorized(String),
    /// 409: the name, email or address is taken.
    Conflict(String),
    /// 429: too many wrong passwords; wait.
    Limited,
}

impl From<io::Error> for StoreError {
    fn from(e: io::Error) -> Self {
        StoreError::Io(e.to_string())
    }
}

/// A file's `meta.json`.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Stored {
    id: String,
    name: String,
    size: u64,
    version: u64,
    created: u64,
    updated: u64,
    owner: String,
    #[serde(default)]
    links: Vec<StoredLink>,
    /// The person who owns it (uploaded it signed in, or opened it with its owner token signed in).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    user: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    team: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    project: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trashed: Option<u64>,
    #[serde(default)]
    public: bool,
    #[serde(default)]
    thumb: bool,
}

/// Who asks: the `Authorization` token (a file's, a link's, or a session's) and the signed-in person.
#[derive(Clone, Debug, Default)]
pub struct Who {
    pub token: String,
    pub user: Option<String>,
}

impl Who {
    pub fn token(token: &str) -> Who {
        Who { token: token.to_string(), user: None }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredLink {
    id: String,
    access: Access,
    created: u64,
    hash: String,
}

/// The cloud files under one data directory.
pub struct Store {
    dir: PathBuf,
    max_bytes: u64,
    pub accounts: Accounts,
}

impl Store {
    /// The store in `dir` (made if missing), refusing documents over `max_bytes`.
    pub fn open(dir: &Path, max_bytes: u64) -> io::Result<Store> {
        Store::open_with(dir, max_bytes, crate::accounts::ITERATIONS)
    }

    /// With `iterations` PBKDF2 rounds for new passwords (tests use few).
    pub fn open_with(dir: &Path, max_bytes: u64, iterations: u32) -> io::Result<Store> {
        fs::create_dir_all(dir.join(FILES))?;
        Ok(Store { dir: dir.to_path_buf(), max_bytes, accounts: Accounts::with_iterations(dir, iterations)? })
    }

    /// Largest document kept, in bytes.
    pub fn max_bytes(&self) -> u64 {
        self.max_bytes
    }

    /// Keep a new document; the answer carries the owner token, which is not kept.
    pub fn upload(&self, name: &str, bytes: &[u8]) -> Result<Uploaded, StoreError> {
        self.upload_as(name, bytes, None, None)
    }

    /// Keep a new document for `user` (signed in), in `project` (one of their teams' projects where
    /// they may edit), or for nobody in particular.
    pub fn upload_as(&self, name: &str, bytes: &[u8], user: Option<&str>, project: Option<&str>) -> Result<Uploaded, StoreError> {
        self.check_size(bytes)?;
        let project = project.filter(|p| !p.is_empty());
        let team = match (user, project) {
            (Some(u), Some(p)) => match self.accounts.project_team(u, p)? {
                Some((t, role)) if role >= Role::Editor => Some(t.id),
                Some(_) => return Err(StoreError::Forbidden("you can only view this project's files")),
                None => return Err(StoreError::Invalid("no such project".into())),
            },
            (None, Some(_)) => return Err(StoreError::Unauthorized("Sign in to add files to a project".into())),
            _ => None,
        };
        let id = new_secret()?;
        let token = new_secret()?;
        let now = now();
        let stored = Stored {
            id: id.clone(),
            name: clean_name(name),
            size: bytes.len() as u64,
            version: 1,
            created: now,
            updated: now,
            owner: hash(&token),
            links: Vec::new(),
            user: user.map(str::to_string),
            project: team.as_ref().and(project).map(str::to_string),
            team: team.clone(),
            trashed: None,
            public: false,
            thumb: false,
        };
        let dir = self.file_dir(&id)?;
        fs::create_dir_all(&dir)?;
        write_atomic(&dir.join(DOC), bytes)?;
        self.write_meta(&stored)?;
        if let Some(u) = user {
            self.accounts.update_user(u, |u| u.files.push(id.clone()))?;
            self.accounts.viewed(u, &id)?;
        }
        if let Some(t) = &team {
            self.accounts.update_team(t, |t| {
                t.files.push(id.clone());
                Ok(())
            })?;
        }
        Ok(Uploaded { meta: meta_of(&stored, Access::Owner), token })
    }

    /// What `token` may do with file `id`, and the file's metadata as it sees it.
    pub fn meta(&self, id: &str, token: &str) -> Result<FileMeta, StoreError> {
        self.meta_who(id, &Who::token(token))
    }

    pub fn meta_who(&self, id: &str, who: &Who) -> Result<FileMeta, StoreError> {
        let (stored, access) = self.authorize(id, who)?;
        Ok(meta_of(&stored, access))
    }

    /// The current version's bytes, with the metadata.
    pub fn read(&self, id: &str, token: &str) -> Result<(FileMeta, Vec<u8>), StoreError> {
        self.read_who(id, &Who::token(token))
    }

    /// [`Self::read`] for `who`; a signed-in person's opening is remembered (Recents), and a file
    /// opened from someone's link lands in their Shared with me.
    pub fn read_who(&self, id: &str, who: &Who) -> Result<(FileMeta, Vec<u8>), StoreError> {
        let (mut stored, access) = self.authorize(id, who)?;
        let bytes = fs::read(self.file_dir(id)?.join(DOC))?;
        if let Some(user) = who.user.as_deref() {
            self.accounts.viewed(user, id)?;
            let token_hash = valid_secret(&who.token).then(|| hash(&who.token));
            let by_owner_token = token_hash.as_deref().is_some_and(|h| same_secret(h, &stored.owner));
            if by_owner_token && stored.user.is_none() {
                // A file uploaded before signing in becomes the person's own.
                stored.user = Some(user.to_string());
                self.write_meta(&stored)?;
                self.accounts.update_user(user, |u| u.files.push(id.to_string()))?;
            } else if stored.user.as_deref() != Some(user)
                && let Some(h) = token_hash
                && let Some(link) = stored.links.iter().find(|l| same_secret(&h, &l.hash))
                && self.accounts.shared(user, id, link.access)?
                && let Some(owner) = stored.user.as_deref()
            {
                let who = self.accounts.person(user);
                self.accounts.notify(owner, format!("{} opened “{}” from your link", who.name, stored.name), Some(id.to_string()))?;
            }
        }
        Ok((meta_of(&stored, access), bytes))
    }

    /// Save a new version. With `base`, refuse it when the cloud has a newer version than `base`.
    pub fn save(&self, id: &str, token: &str, base: Option<u64>, bytes: &[u8]) -> Result<FileMeta, StoreError> {
        self.save_who(id, &Who::token(token), base, bytes)
    }

    pub fn save_who(&self, id: &str, who: &Who, base: Option<u64>, bytes: &[u8]) -> Result<FileMeta, StoreError> {
        let (mut stored, access) = self.authorize(id, who)?;
        if !access.can_edit() {
            return Err(StoreError::Forbidden("this link can only view the file"));
        }
        if base.is_some_and(|b| b != stored.version) {
            return Err(StoreError::Stale { current: stored.version });
        }
        self.check_size(bytes)?;
        write_atomic(&self.file_dir(id)?.join(DOC), bytes)?;
        stored.version = stored.version.saturating_add(1);
        stored.size = bytes.len() as u64;
        stored.updated = now();
        self.write_meta(&stored)?;
        Ok(meta_of(&stored, access))
    }

    pub fn rename(&self, id: &str, token: &str, name: &str) -> Result<FileMeta, StoreError> {
        self.rename_who(id, &Who::token(token), name)
    }

    pub fn rename_who(&self, id: &str, who: &Who, name: &str) -> Result<FileMeta, StoreError> {
        let mut stored = self.owned(id, who)?;
        stored.name = clean_name(name);
        self.write_meta(&stored)?;
        Ok(meta_of(&stored, Access::Owner))
    }

    /// Remove the file for good (its owner).
    pub fn remove(&self, id: &str, token: &str) -> Result<(), StoreError> {
        self.remove_who(id, &Who::token(token))
    }

    pub fn remove_who(&self, id: &str, who: &Who) -> Result<(), StoreError> {
        let stored = self.owned(id, who)?;
        fs::remove_dir_all(self.file_dir(id)?)?;
        if let Some(u) = &stored.user {
            self.accounts.update_user(u, |u| u.files.retain(|f| f != id))?;
        }
        if let Some(t) = &stored.team {
            // The file is gone either way; a team that went too has nothing to update.
            let _ = self.accounts.update_team(t, |t| {
                t.files.retain(|f| f != id);
                Ok(())
            });
        }
        Ok(())
    }

    /// Put the file in its owner's trash (`true`) or take it out.
    pub fn trash(&self, id: &str, who: &Who, trashed: bool) -> Result<FileEntry, StoreError> {
        let mut stored = self.owned(id, who)?;
        stored.trashed = trashed.then(now);
        self.write_meta(&stored)?;
        Ok(self.entry(&stored, Access::Owner, who.user.as_deref()))
    }

    /// List the file in Community (anyone may open it to view), or stop.
    pub fn publish(&self, id: &str, who: &Who, public: bool) -> Result<FileEntry, StoreError> {
        let mut stored = self.owned(id, who)?;
        stored.public = public;
        self.write_meta(&stored)?;
        Ok(self.entry(&stored, Access::Owner, who.user.as_deref()))
    }

    /// Move the file into `project` (one where its owner may edit) or, `None`, to Drafts.
    pub fn move_to(&self, id: &str, who: &Who, project: Option<&str>) -> Result<FileEntry, StoreError> {
        let mut stored = self.owned(id, who)?;
        let user = who.user.as_deref().ok_or_else(|| StoreError::Unauthorized("Sign in to move files".into()))?;
        let team = match project {
            Some(p) => match self.accounts.project_team(user, p)? {
                Some((t, role)) if role >= Role::Editor => Some(t.id),
                Some(_) => return Err(StoreError::Forbidden("you can only view this project's files")),
                None => return Err(StoreError::Invalid("no such project".into())),
            },
            None => None,
        };
        if let Some(old) = stored.team.take().filter(|t| Some(t) != team.as_ref()) {
            // A team that is gone has no list to take the file out of.
            let _ = self.accounts.update_team(&old, |t| {
                t.files.retain(|f| f != id);
                Ok(())
            });
        }
        if let Some(t) = &team {
            self.accounts.update_team(t, |t| {
                if !t.files.iter().any(|f| f == id) {
                    t.files.push(id.to_string());
                }
                Ok(())
            })?;
        }
        stored.team = team;
        stored.project = stored.team.as_ref().and(project).map(str::to_string);
        self.write_meta(&stored)?;
        Ok(self.entry(&stored, Access::Owner, Some(user)))
    }

    /// Keep `png` as the file's thumbnail (anyone who may edit it).
    pub fn put_thumb(&self, id: &str, who: &Who, png: &[u8]) -> Result<(), StoreError> {
        let (mut stored, access) = self.authorize(id, who)?;
        if !access.can_edit() {
            return Err(StoreError::Forbidden("this link can only view the file"));
        }
        if png.len() > MAX_THUMB_BYTES {
            return Err(StoreError::TooLarge);
        }
        if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(StoreError::Invalid("a thumbnail is a PNG image".into()));
        }
        write_atomic(&self.file_dir(id)?.join(THUMB), png)?;
        if !stored.thumb {
            stored.thumb = true;
            self.write_meta(&stored)?;
        }
        Ok(())
    }

    pub fn thumb(&self, id: &str, who: &Who) -> Result<Vec<u8>, StoreError> {
        let (stored, _) = self.authorize(id, who)?;
        if !stored.thumb {
            return Err(StoreError::NotFound);
        }
        Ok(fs::read(self.file_dir(id)?.join(THUMB))?)
    }

    pub fn links(&self, id: &str, token: &str) -> Result<Vec<LinkInfo>, StoreError> {
        self.links_who(id, &Who::token(token))
    }

    pub fn links_who(&self, id: &str, who: &Who) -> Result<Vec<LinkInfo>, StoreError> {
        let stored = self.owned(id, who)?;
        Ok(stored.links.iter().map(info_of).collect())
    }

    /// A new share link giving `access` (edit or view); the answer carries its token.
    pub fn create_link(&self, id: &str, token: &str, access: Access) -> Result<NewLink, StoreError> {
        self.create_link_who(id, &Who::token(token), access)
    }

    pub fn create_link_who(&self, id: &str, who: &Who, access: Access) -> Result<NewLink, StoreError> {
        if access.is_owner() {
            return Err(StoreError::Invalid("a share link gives edit or view access".into()));
        }
        let mut stored = self.owned(id, who)?;
        if stored.links.len() >= MAX_LINKS {
            return Err(StoreError::Invalid(format!("a file keeps at most {MAX_LINKS} share links")));
        }
        let link_token = new_secret()?;
        let link = StoredLink { id: new_secret()?, access, created: now(), hash: hash(&link_token) };
        let info = info_of(&link);
        stored.links.push(link);
        self.write_meta(&stored)?;
        Ok(NewLink { info, token: link_token })
    }

    pub fn revoke_link(&self, id: &str, token: &str, link: &str) -> Result<(), StoreError> {
        self.revoke_link_who(id, &Who::token(token), link)
    }

    pub fn revoke_link_who(&self, id: &str, who: &Who, link: &str) -> Result<(), StoreError> {
        let mut stored = self.owned(id, who)?;
        let before = stored.links.len();
        stored.links.retain(|l| l.id != link);
        if stored.links.len() == before {
            return Err(StoreError::NotFound);
        }
        self.write_meta(&stored)
    }

    /// How many files the store holds.
    pub fn count(&self) -> usize {
        fs::read_dir(self.dir.join(FILES)).map(|d| d.filter_map(Result::ok).count()).unwrap_or(0)
    }

    /// The files `user` sees in `view` whose names contain `query` (any case), the newest first.
    pub fn list(&self, user: &str, view: &View, query: &str) -> Result<Vec<FileEntry>, StoreError> {
        let me = self.accounts.user(user)?.ok_or_else(|| StoreError::Unauthorized("Sign in again".into()))?;
        let mut teams: Vec<StoredTeam> = Vec::new();
        for t in &me.teams {
            if let Some(team) = self.accounts.team(t)? {
                teams.push(team);
            }
        }
        let mut ids: Vec<String> = match view {
            View::Recent => me.viewed.keys().cloned().chain(me.files.iter().cloned()).collect(),
            View::Shared => me.shared.iter().map(|s| s.file.clone()).chain(teams.iter().flat_map(|t| t.files.iter().cloned())).collect(),
            View::Drafts | View::Trash => me.files.clone(),
            View::Project(p) => teams.iter().filter(|t| t.project(p).is_some()).flat_map(|t| t.files.iter().cloned()).collect(),
            View::Team(id) => teams.iter().filter(|t| &t.id == id).flat_map(|t| t.files.iter().cloned()).collect(),
        };
        ids.sort();
        ids.dedup();
        let needle = query.trim().to_lowercase();
        let mut out = Vec::new();
        for id in ids {
            let Ok(stored) = self.read_meta(&id) else { continue };
            let Some(access) = self.user_access(&stored, user, &teams, &me.shared) else { continue };
            let mine = stored.user.as_deref() == Some(user);
            let keep = match view {
                View::Recent => stored.trashed.is_none() && (me.viewed.contains_key(&id) || mine),
                View::Shared => stored.trashed.is_none() && !mine,
                View::Drafts => stored.trashed.is_none() && mine && stored.project.is_none(),
                View::Trash => stored.trashed.is_some() && mine,
                View::Project(p) => stored.trashed.is_none() && stored.project.as_deref() == Some(p.as_str()),
                View::Team(t) => stored.trashed.is_none() && stored.team.as_deref() == Some(t.as_str()),
            };
            if keep && (needle.is_empty() || stored.name.to_lowercase().contains(&needle)) {
                let mut e = self.entry(&stored, access, None);
                e.viewed = me.viewed.get(&id).copied().unwrap_or(0);
                out.push(e);
            }
        }
        match view {
            View::Recent => out.sort_by_key(|e| std::cmp::Reverse(e.viewed.max(if e.owner.id == user { e.meta.updated } else { 0 }))),
            View::Trash => out.sort_by_key(|e| std::cmp::Reverse(e.trashed)),
            _ => out.sort_by_key(|e| std::cmp::Reverse(e.meta.updated)),
        }
        out.truncate(MAX_LISTED);
        Ok(out)
    }

    /// Files listed in Community whose names contain `query`, the newest first.
    pub fn community(&self, query: &str, user: Option<&str>) -> Result<Vec<FileEntry>, StoreError> {
        let needle = query.trim().to_lowercase();
        let mut out = Vec::new();
        for entry in fs::read_dir(self.dir.join(FILES))?.filter_map(Result::ok) {
            let id = entry.file_name().to_string_lossy().into_owned();
            let Ok(stored) = self.read_meta(&id) else { continue };
            if stored.public && stored.trashed.is_none() && (needle.is_empty() || stored.name.to_lowercase().contains(&needle)) {
                let access = if user.is_some() && stored.user.as_deref() == user { Access::Owner } else { Access::View };
                out.push(self.entry(&stored, access, user));
            }
        }
        out.sort_by_key(|e| std::cmp::Reverse(e.meta.updated));
        out.truncate(MAX_LISTED);
        Ok(out)
    }

    /// How many files (not in the trash) each project of the teams `teams` holds.
    pub fn project_counts(&self, teams: &[String]) -> HashMap<String, u64> {
        let mut counts = HashMap::new();
        for t in teams {
            let Ok(Some(team)) = self.accounts.team(t) else { continue };
            for f in &team.files {
                if let Ok(s) = self.read_meta(f)
                    && s.trashed.is_none()
                    && let Some(p) = s.project
                {
                    *counts.entry(p).or_insert(0) += 1;
                }
            }
        }
        counts
    }

    fn entry(&self, s: &Stored, access: Access, user: Option<&str>) -> FileEntry {
        let owner = s.user.as_deref().map(|u| self.accounts.person(u)).unwrap_or_default();
        let viewed = user.and_then(|u| self.accounts.user(u).ok().flatten()).and_then(|u| u.viewed.get(&s.id).copied()).unwrap_or(0);
        FileEntry {
            meta: meta_of(s, access),
            owner,
            team: s.team.clone(),
            project: s.project.clone(),
            viewed,
            trashed: s.trashed,
            public: s.public,
            thumb: s.thumb,
        }
    }

    fn owned(&self, id: &str, who: &Who) -> Result<Stored, StoreError> {
        match self.authorize(id, who)? {
            (stored, Access::Owner) => Ok(stored),
            _ => Err(StoreError::Forbidden("only the file's owner can do this")),
        }
    }

    /// What `who` may do with file `id`: the most its token (the owner's, a link's, or a session's)
    /// and the signed-in person (owner, team member, someone the file was shared with) allow; a
    /// file in Community anyone may view.
    fn authorize(&self, id: &str, who: &Who) -> Result<(Stored, Access), StoreError> {
        let stored = self.read_meta(id)?;
        let mut best: Option<Access> = None;
        let mut user = who.user.clone();
        if valid_secret(&who.token) {
            let h = hash(&who.token);
            if same_secret(&h, &stored.owner) {
                return Ok((stored, Access::Owner));
            }
            best = stored.links.iter().find(|l| same_secret(&h, &l.hash)).map(|l| l.access);
            if best.is_none() && user.is_none() {
                // The app may send its session as the token (live rooms, files it has no token for).
                user = self.accounts.session_user(&who.token);
            }
        }
        if let Some(u) = user.as_deref()
            && let Some(me) = self.accounts.user(u)?
        {
            let mut teams = Vec::new();
            if let Some(t) = stored.team.as_deref().filter(|t| me.teams.iter().any(|m| m == t))
                && let Some(team) = self.accounts.team(t)?
            {
                teams.push(team);
            }
            best = best.max(self.user_access(&stored, u, &teams, &me.shared));
        }
        if stored.public && stored.trashed.is_none() {
            best = best.max(Some(Access::View));
        }
        match best {
            Some(a) => Ok((stored, a)),
            None => Err(StoreError::NotFound),
        }
    }

    /// What signed-in `user` (in `teams`, with the files `shared` with them) may do with `stored`.
    fn user_access(&self, stored: &Stored, user: &str, teams: &[StoredTeam], shared: &[SharedFile]) -> Option<Access> {
        if stored.user.as_deref() == Some(user) {
            return Some(Access::Owner);
        }
        let mut best = shared.iter().find(|s| s.file == stored.id).map(|s| s.access);
        if let (Some(t), Some(p)) = (stored.team.as_deref(), stored.project.as_deref())
            && let Some(team) = teams.iter().find(|x| x.id == t)
            && team.project(p).is_some_and(|p| p.shared)
            && let Some(role) = team.role_of(user)
        {
            best = best.max(Some(role.access()));
        }
        if stored.public && stored.trashed.is_none() {
            best = best.max(Some(Access::View));
        }
        best
    }

    fn check_size(&self, bytes: &[u8]) -> Result<(), StoreError> {
        if bytes.is_empty() {
            return Err(StoreError::Invalid("the document is empty".into()));
        }
        if bytes.len() as u64 > self.max_bytes {
            return Err(StoreError::TooLarge);
        }
        Ok(())
    }

    /// The directory of file `id`; refuses an id that isn't one (it names a path).
    fn file_dir(&self, id: &str) -> Result<PathBuf, StoreError> {
        if !valid_secret(id) {
            return Err(StoreError::NotFound);
        }
        Ok(self.dir.join(FILES).join(id))
    }

    fn read_meta(&self, id: &str) -> Result<Stored, StoreError> {
        let path = self.file_dir(id)?.join(META);
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Err(StoreError::NotFound),
            Err(e) => return Err(e.into()),
        };
        serde_json::from_slice(&bytes).map_err(|e| StoreError::Io(format!("{}: {e}", path.display())))
    }

    fn write_meta(&self, stored: &Stored) -> Result<(), StoreError> {
        let json = serde_json::to_vec_pretty(stored).map_err(|e| StoreError::Io(e.to_string()))?;
        write_atomic(&self.file_dir(&stored.id)?.join(META), &json)?;
        Ok(())
    }
}

fn meta_of(s: &Stored, access: Access) -> FileMeta {
    FileMeta { id: s.id.clone(), name: s.name.clone(), size: s.size, version: s.version, updated: s.updated, access }
}

fn info_of(l: &StoredLink) -> LinkInfo {
    LinkInfo { id: l.id.clone(), access: l.access, created: l.created }
}

/// Replace `path` with `bytes` atomically.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut name = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    name.push(".tmp");
    let tmp = path.with_file_name(name);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// 128 random bits as lowercase hex.
pub(crate) fn new_secret() -> Result<String, StoreError> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| StoreError::Io(format!("no secure random numbers: {e}")))?;
    Ok(hex(&b))
}

fn hash(token: &str) -> String {
    hex(&Sha256::new().chain_update(b"vectorcraft cloud token\0").chain_update(token.as_bytes()).finalize())
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Compare two secrets in time that doesn't depend on where they differ.
pub(crate) fn same_secret(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("vectorcraft-server-test-{}", new_secret().unwrap()));
        (Store::open_with(&dir, 1000, 3).unwrap(), dir)
    }

    #[test]
    fn the_owner_shares_with_links_that_edit_or_only_view() {
        let (s, dir) = store();
        let up = s.upload("Poster.vectorcraft", b"v1").unwrap();
        let id = &up.meta.id;
        assert_eq!((up.meta.version, up.meta.access), (1, Access::Owner));

        let edit = s.create_link(id, &up.token, Access::Edit).unwrap();
        let view = s.create_link(id, &up.token, Access::View).unwrap();
        assert_eq!(s.read(id, &view.token).unwrap(), (FileMeta { access: Access::View, ..up.meta.clone() }, b"v1".to_vec()));

        let saved = s.save(id, &edit.token, Some(1), b"v2").unwrap();
        assert_eq!((saved.version, saved.access), (2, Access::Edit));
        assert_eq!(s.save(id, &view.token, None, b"v3"), Err(StoreError::Forbidden("this link can only view the file")));
        assert!(matches!(s.create_link(id, &edit.token, Access::View), Err(StoreError::Forbidden(_))));
        assert!(matches!(s.create_link(id, &up.token, Access::Owner), Err(StoreError::Invalid(_))));

        s.revoke_link(id, &up.token, &view.info.id).unwrap();
        assert_eq!(s.read(id, &view.token), Err(StoreError::NotFound));
        assert_eq!(s.links(id, &up.token).unwrap(), vec![edit.info]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_save_over_a_newer_version_is_refused() {
        let (s, dir) = store();
        let up = s.upload("a", b"one").unwrap();
        s.save(&up.meta.id, &up.token, Some(1), b"two").unwrap();
        assert_eq!(s.save(&up.meta.id, &up.token, Some(1), b"three"), Err(StoreError::Stale { current: 2 }));
        // Without a base version the save goes ahead (Overwrite).
        assert_eq!(s.save(&up.meta.id, &up.token, None, b"three").unwrap().version, 3);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn wrong_tokens_and_ids_find_nothing() {
        let (s, dir) = store();
        let up = s.upload("a", b"x").unwrap();
        let other = new_secret().unwrap();
        assert_eq!(s.meta(&up.meta.id, &other), Err(StoreError::NotFound));
        assert_eq!(s.meta(&up.meta.id, "short"), Err(StoreError::NotFound));
        assert_eq!(s.meta("../../etc", &up.token), Err(StoreError::NotFound));
        assert_eq!(s.meta(&other, &up.token), Err(StoreError::NotFound));
        assert_eq!(s.upload("big", &[0; 1001]).map(|_| ()), Err(StoreError::TooLarge));
        assert!(matches!(s.upload("empty", b""), Err(StoreError::Invalid(_))));
        s.remove(&up.meta.id, &up.token).unwrap();
        assert_eq!(s.meta(&up.meta.id, &up.token), Err(StoreError::NotFound));
        assert_eq!(s.count(), 0);
        let _ = fs::remove_dir_all(dir);
    }

    fn names(v: Vec<FileEntry>) -> Vec<String> {
        v.into_iter().map(|e| e.meta.name).collect()
    }

    fn me(sess: &vectorcraft_cloud::account::Session) -> Who {
        Who { token: String::new(), user: Some(sess.user.id.clone()) }
    }

    /// The workspace [`a_signed_in_workspace_lists_recents_drafts_projects_shared_trash_and_community`] builds.
    struct Workspace<'a> {
        s: &'a Store,
        daler: &'a vectorcraft_cloud::account::Session,
        aziz: &'a vectorcraft_cloud::account::Session,
        stranger: &'a vectorcraft_cloud::account::Session,
        team: &'a str,
        shared: &'a str,
        draft: &'a Uploaded,
        poster: &'a Uploaded,
        secret: &'a Uploaded,
    }

    /// Trash and restore, publishing to the community, moving a draft, thumbnails, and claiming an
    /// anonymous upload, in that workspace.
    fn trash_publish_move_and_claim(w: &Workspace) {
        // Trash, restore, purge.
        assert!(matches!(w.s.trash(&w.draft.meta.id, &me(w.aziz), true), Err(StoreError::Forbidden(_))));
        w.s.trash(&w.draft.meta.id, &me(w.daler), true).unwrap();
        assert_eq!(names(w.s.list(&w.daler.user.id, &View::Trash, "").unwrap()), ["Draft"]);
        assert!(names(w.s.list(&w.daler.user.id, &View::Drafts, "").unwrap()).is_empty());
        w.s.trash(&w.draft.meta.id, &me(w.daler), false).unwrap();
        assert_eq!(names(w.s.list(&w.daler.user.id, &View::Drafts, "").unwrap()), ["Draft"]);

        // Community: anyone may view a published file.
        assert_eq!(w.s.meta_who(&w.secret.meta.id, &me(w.stranger)), Err(StoreError::NotFound));
        w.s.publish(&w.secret.meta.id, &me(w.daler), true).unwrap();
        assert_eq!(names(w.s.community("", None).unwrap()), ["Secret"]);
        assert_eq!(w.s.meta_who(&w.secret.meta.id, &me(w.stranger)).unwrap().access, Access::View);
        assert_eq!(w.s.meta_who(&w.secret.meta.id, &Who::default()).unwrap().access, Access::View);

        // Move a draft into a project; counts follow.
        w.s.move_to(&w.draft.meta.id, &me(w.daler), Some(w.shared)).unwrap();
        assert_eq!(w.s.project_counts(&[w.team.to_owned()]).get(w.shared), Some(&2));
        assert!(names(w.s.list(&w.daler.user.id, &View::Drafts, "").unwrap()).is_empty());

        // Thumbnails: PNG only, editors only.
        let png: &[u8] = &[0x89, b'P', b'N', b'G', 13, 10, 26, 10, 1, 2, 3];
        assert!(matches!(w.s.put_thumb(&w.poster.meta.id, &me(w.aziz), png), Err(StoreError::Forbidden(_))));
        assert!(matches!(w.s.put_thumb(&w.poster.meta.id, &me(w.daler), b"GIF89a"), Err(StoreError::Invalid(_))));
        w.s.put_thumb(&w.poster.meta.id, &me(w.daler), png).unwrap();
        assert_eq!(w.s.thumb(&w.poster.meta.id, &me(w.aziz)).unwrap(), png.to_vec());
        assert!(w.s.list(&w.aziz.user.id, &View::Shared, "post").unwrap()[0].thumb);

        // An anonymous upload opened with its owner token while signed in becomes the person's.
        let anon = w.s.upload("Old", b"o").unwrap();
        w.s.read_who(&anon.meta.id, &Who { token: anon.token.clone(), user: Some(w.aziz.user.id.clone()) }).unwrap();
        assert_eq!(names(w.s.list(&w.aziz.user.id, &View::Drafts, "").unwrap()), ["Old"]);
    }

    #[test]
    fn a_signed_in_workspace_lists_recents_drafts_projects_shared_trash_and_community() {
        use vectorcraft_cloud::account::{CreateProject, CreateTeam, Invite, SignUp};
        let (s, dir) = store();
        let su = |n: &str, e: &str| s.accounts.sign_up(&SignUp { name: n.into(), email: e.into(), password: "password1".into() }).unwrap();
        let daler = su("Daler", "daler@x.co");
        let aziz = su("Aziz", "aziz@x.co");
        let team = s
            .accounts
            .create_team(
                &daler.user.id,
                &CreateTeam {
                    name: "Inexbrand".into(),
                    slug: String::new(),
                    invites: vec![Invite { email: "aziz@x.co".into(), role: Role::Viewer }],
                },
            )
            .unwrap();
        let shared =
            s.accounts.create_project(&daler.user.id, &team.id, &CreateProject { name: "Brand".into(), preset: "A4".into(), shared: true }).unwrap();
        let private = s
            .accounts
            .create_project(&daler.user.id, &team.id, &CreateProject { name: "Mine".into(), preset: String::new(), shared: false })
            .unwrap();

        let draft = s.upload_as("Draft", b"d", Some(&daler.user.id), None).unwrap();
        let poster = s.upload_as("Poster", b"p", Some(&daler.user.id), Some(&shared.id)).unwrap();
        let secret = s.upload_as("Secret", b"s", Some(&daler.user.id), Some(&private.id)).unwrap();
        // A viewer can't add files to the team's projects.
        assert!(matches!(s.upload_as("x", b"x", Some(&aziz.user.id), Some(&shared.id)), Err(StoreError::Forbidden(_))));

        let mut recent = names(s.list(&daler.user.id, &View::Recent, "").unwrap());
        recent.sort();
        assert_eq!(recent, ["Draft", "Poster", "Secret"]);
        assert_eq!(names(s.list(&daler.user.id, &View::Drafts, "").unwrap()), ["Draft"]);
        assert_eq!(names(s.list(&daler.user.id, &View::Project(shared.id.clone()), "").unwrap()), ["Poster"]);
        assert_eq!(names(s.list(&daler.user.id, &View::Recent, "post").unwrap()), ["Poster"]);

        // Aziz sees the shared project's file (to view), not the private one's.
        assert_eq!(names(s.list(&aziz.user.id, &View::Shared, "").unwrap()), ["Poster"]);
        assert_eq!(s.meta_who(&poster.meta.id, &me(&aziz)).unwrap().access, Access::View);
        assert_eq!(s.meta_who(&secret.meta.id, &me(&aziz)), Err(StoreError::NotFound));
        assert!(matches!(s.save_who(&poster.meta.id, &me(&aziz), None, b"p2"), Err(StoreError::Forbidden(_))));
        // A session sent as the token works like the session header (live rooms).
        assert_eq!(s.meta(&poster.meta.id, &aziz.token).unwrap().access, Access::View);

        // A link Aziz opens signed in lands in his Shared with me, and Daler hears of it.
        let link = s.create_link_who(&draft.meta.id, &me(&daler), Access::Edit).unwrap();
        s.read_who(&draft.meta.id, &Who { token: link.token.clone(), user: Some(aziz.user.id.clone()) }).unwrap();
        assert_eq!(s.meta_who(&draft.meta.id, &me(&aziz)).unwrap().access, Access::Edit);
        let mut sh = names(s.list(&aziz.user.id, &View::Shared, "").unwrap());
        sh.sort();
        assert_eq!(sh, ["Draft", "Poster"]);
        assert!(s.accounts.notifications(&daler.user.id).unwrap()[0].text.contains("Aziz opened"));

        let stranger = su("S", "s@x.co");
        trash_publish_move_and_claim(&Workspace {
            s: &s,
            daler: &daler,
            aziz: &aziz,
            stranger: &stranger,
            team: &team.id,
            shared: &shared.id,
            draft: &draft,
            poster: &poster,
            secret: &secret,
        });
        let _ = fs::remove_dir_all(dir);
    }
}
