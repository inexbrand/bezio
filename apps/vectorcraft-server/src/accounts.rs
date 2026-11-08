//! People, their sessions, teams and projects.
//!
//! ```text
//! <data>/users/<id>.json        name, email, password hash, own files, files shared with them,
//!                               when they last opened each file, teams, notifications
//! <data>/users/emails.json      email → user id
//! <data>/sessions/<hash>.json   who a session token signs in, and since when
//! <data>/teams/<id>.json        name, address, members, invitations, projects, files
//! <data>/teams/slugs.json       address → team id
//! <data>/invites.json           email → the teams waiting for it
//! ```
//!
//! Passwords are kept as PBKDF2-HMAC-SHA256 with a random salt; session tokens, like file tokens,
//! only as hashes. Every change goes through one lock (a read, a change, an atomic write), so two
//! requests never lose each other's changes to the same person or team.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vectorcraft_cloud::account::{
    AVATAR_COLORS, CreateProject, CreateTeam, Invite, MAX_INVITES, MAX_PASSWORD, MIN_PASSWORD, Me, Member, Notification, Person, Project, Role,
    Session, SignIn, SignUp, Team, User, clean_email, clean_label, slug_of, valid_slug,
};
use vectorcraft_cloud::{Access, valid_secret};

use crate::store::{StoreError, hex, new_secret, now, same_secret, write_atomic};

const USERS: &str = "users";
const EMAILS: &str = "emails.json";
const SESSIONS: &str = "sessions";
const TEAMS: &str = "teams";
const SLUGS: &str = "slugs.json";
const INVITES: &str = "invites.json";

/// PBKDF2 rounds for new passwords.
pub const ITERATIONS: u32 = 310_000;
/// A session lasts this long, in seconds (90 days).
pub const SESSION_SECONDS: u64 = 90 * 24 * 3600;
/// Wrong passwords for one email before sign-in waits [`LOCKOUT_SECONDS`].
const MAX_FAILURES: u32 = 10;
const LOCKOUT_SECONDS: u64 = 15 * 60;
/// Most remembered per person: opened files, shared files, notifications; teams and projects.
const MAX_VIEWED: usize = 1000;
const MAX_SHARED: usize = 1000;
const MAX_NOTIFICATIONS: usize = 100;
const MAX_TEAMS: usize = 50;
const MAX_PROJECTS: usize = 500;
const MAX_MEMBERS: usize = 500;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Password {
    salt: String,
    hash: String,
    iterations: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct SharedFile {
    pub file: String,
    pub access: Access,
    pub at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct StoredUser {
    pub id: String,
    pub name: String,
    pub email: String,
    #[serde(default)]
    pub color: u8,
    password: Password,
    pub created: u64,
    /// Files the person owns.
    #[serde(default)]
    pub files: Vec<String>,
    /// Files opened from someone's link while signed in.
    #[serde(default)]
    pub shared: Vec<SharedFile>,
    /// When each file was last opened.
    #[serde(default)]
    pub viewed: BTreeMap<String, u64>,
    #[serde(default)]
    pub teams: Vec<String>,
    #[serde(default)]
    pub notifications: Vec<Notification>,
}

impl StoredUser {
    pub fn user(&self) -> User {
        User { id: self.id.clone(), name: self.name.clone(), email: self.email.clone(), color: self.color }
    }
    pub fn person(&self) -> Person {
        Person { id: self.id.clone(), name: self.name.clone(), color: self.color }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct StoredMember {
    pub user: String,
    pub role: Role,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct StoredProject {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub preset: String,
    pub shared: bool,
    pub created: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct StoredTeam {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub created: u64,
    pub members: Vec<StoredMember>,
    #[serde(default)]
    pub invites: Vec<Invite>,
    #[serde(default)]
    pub projects: Vec<StoredProject>,
    /// Files in the team's projects.
    #[serde(default)]
    pub files: Vec<String>,
}

impl StoredTeam {
    pub fn role_of(&self, user: &str) -> Option<Role> {
        self.members.iter().find(|m| m.user == user).map(|m| m.role)
    }
    pub fn project(&self, id: &str) -> Option<&StoredProject> {
        self.projects.iter().find(|p| p.id == id)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredSession {
    user: String,
    created: u64,
}

/// The accounts under one data directory.
pub struct Accounts {
    dir: PathBuf,
    iterations: u32,
    lock: Mutex<()>,
    /// Wrong passwords by email: how many, since when.
    failures: Mutex<HashMap<String, (u32, u64)>>,
}

impl Accounts {
    pub fn open(dir: &Path) -> io::Result<Accounts> {
        Accounts::with_iterations(dir, ITERATIONS)
    }

    /// With `iterations` PBKDF2 rounds for new passwords (tests use few).
    pub fn with_iterations(dir: &Path, iterations: u32) -> io::Result<Accounts> {
        for sub in [USERS, SESSIONS, TEAMS] {
            fs::create_dir_all(dir.join(sub))?;
        }
        Ok(Accounts { dir: dir.to_path_buf(), iterations: iterations.max(1), lock: Mutex::new(()), failures: Mutex::default() })
    }

    pub(crate) fn guard(&self) -> MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    // ---- sign up, in, out ----

    pub fn sign_up(&self, req: &SignUp) -> Result<Session, StoreError> {
        let name = clean_label(&req.name).ok_or_else(|| StoreError::Invalid("Enter your name".into()))?;
        let email = clean_email(&req.email).ok_or_else(|| StoreError::Invalid("Enter a valid email address".into()))?;
        check_password(&req.password)?;
        let password = self.hash_password(&req.password)?;
        let _g = self.guard();
        let mut emails: BTreeMap<String, String> = self.read_json(&self.dir.join(USERS).join(EMAILS))?.unwrap_or_default();
        if emails.contains_key(&email) {
            return Err(StoreError::Conflict("An account with this email already exists. Sign in instead.".into()));
        }
        let id = new_secret()?;
        let color = u8::from_str_radix(id.get(..2).unwrap_or("0"), 16).unwrap_or(0) % AVATAR_COLORS;
        let mut user = StoredUser {
            id: id.clone(),
            name,
            email: email.clone(),
            color,
            password,
            created: now(),
            files: Vec::new(),
            shared: Vec::new(),
            viewed: BTreeMap::new(),
            teams: Vec::new(),
            notifications: Vec::new(),
        };
        emails.insert(email, id.clone());
        self.join_invited(&mut user)?;
        self.write_user(&user)?;
        self.write_json(&self.dir.join(USERS).join(EMAILS), &emails)?;
        self.new_session(user.user())
    }

    pub fn sign_in(&self, req: &SignIn) -> Result<Session, StoreError> {
        let wrong = || StoreError::Unauthorized("Wrong email or password".into());
        let email = clean_email(&req.email).ok_or_else(wrong)?;
        if req.password.len() > MAX_PASSWORD {
            return Err(wrong());
        }
        if self.locked_out(&email) {
            return Err(StoreError::Limited);
        }
        let id = {
            let _g = self.guard();
            let emails: BTreeMap<String, String> = self.read_json(&self.dir.join(USERS).join(EMAILS))?.unwrap_or_default();
            emails.get(&email).cloned()
        };
        let Some(user) = id.map(|id| self.user(&id)).transpose()?.flatten() else {
            // As long as a real check, so timing doesn't tell which emails have accounts.
            let _ = pbkdf2(req.password.as_bytes(), b"no such account", self.iterations);
            self.failed(&email);
            return Err(wrong());
        };
        let p = &user.password;
        let salt = unhex(&p.salt).unwrap_or_default();
        if !same_secret(&hex(&pbkdf2(req.password.as_bytes(), &salt, p.iterations)), &p.hash) {
            self.failed(&email);
            return Err(wrong());
        }
        self.failures.lock().unwrap_or_else(|e| e.into_inner()).remove(&email);
        let _g = self.guard();
        let mut user = self.user(&user.id)?.ok_or_else(wrong)?;
        if self.join_invited(&mut user)? {
            self.write_user(&user)?;
        }
        self.new_session(user.user())
    }

    pub fn sign_out(&self, token: &str) -> Result<(), StoreError> {
        if valid_secret(token) {
            let _ = fs::remove_file(self.session_path(token));
        }
        Ok(())
    }

    /// The person a session token signs in; `None` for no, an unknown or an expired session.
    pub fn session_user(&self, token: &str) -> Option<String> {
        if !valid_secret(token) {
            return None;
        }
        let path = self.session_path(token);
        let s: StoredSession = self.read_json(&path).ok().flatten()?;
        if now().saturating_sub(s.created) > SESSION_SECONDS {
            let _ = fs::remove_file(path);
            return None;
        }
        Some(s.user)
    }

    fn new_session(&self, user: User) -> Result<Session, StoreError> {
        let token = new_secret()?;
        self.write_json(&self.session_path(&token), &StoredSession { user: user.id.clone(), created: now() })?;
        Ok(Session { token, user })
    }

    fn session_path(&self, token: &str) -> PathBuf {
        let h = hex(&Sha256::new().chain_update(b"vectorcraft session\0").chain_update(token.as_bytes()).finalize());
        self.dir.join(SESSIONS).join(format!("{h}.json"))
    }

    fn hash_password(&self, password: &str) -> Result<Password, StoreError> {
        let salt = new_secret()?;
        let hash = hex(&pbkdf2(password.as_bytes(), salt.as_bytes(), self.iterations));
        Ok(Password { salt: hex(salt.as_bytes()), hash, iterations: self.iterations })
    }

    fn locked_out(&self, email: &str) -> bool {
        let f = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        f.get(email).is_some_and(|(n, since)| *n >= MAX_FAILURES && now().saturating_sub(*since) < LOCKOUT_SECONDS)
    }

    fn failed(&self, email: &str) {
        let mut f = self.failures.lock().unwrap_or_else(|e| e.into_inner());
        if f.len() > 100_000 {
            f.clear();
        }
        let t = now();
        let e = f.entry(email.to_string()).or_insert((0, t));
        if t.saturating_sub(e.1) >= LOCKOUT_SECONDS {
            *e = (0, t);
        }
        e.0 = e.0.saturating_add(1);
    }

    // ---- people ----

    pub(crate) fn user(&self, id: &str) -> Result<Option<StoredUser>, StoreError> {
        if !valid_secret(id) {
            return Ok(None);
        }
        self.read_json(&self.dir.join(USERS).join(format!("{id}.json")))
    }

    pub(crate) fn write_user(&self, u: &StoredUser) -> Result<(), StoreError> {
        self.write_json(&self.dir.join(USERS).join(format!("{}.json", u.id)), u)
    }

    /// Change person `id` under the lock; `None` when there's no such person.
    pub(crate) fn update_user<R>(&self, id: &str, f: impl FnOnce(&mut StoredUser) -> R) -> Result<Option<R>, StoreError> {
        let _g = self.guard();
        let Some(mut u) = self.user(id)? else { return Ok(None) };
        let r = f(&mut u);
        self.write_user(&u)?;
        Ok(Some(r))
    }

    pub(crate) fn person(&self, id: &str) -> Person {
        self.user(id).ok().flatten().map(|u| u.person()).unwrap_or_else(|| Person { id: id.to_string(), name: "Someone".into(), color: 0 })
    }

    /// Remember that `user` opened `file` now.
    pub(crate) fn viewed(&self, user: &str, file: &str) -> Result<(), StoreError> {
        self.update_user(user, |u| {
            u.viewed.insert(file.to_string(), now());
            if u.viewed.len() > MAX_VIEWED
                && let Some(oldest) = u.viewed.iter().min_by_key(|(_, t)| **t).map(|(k, _)| k.clone())
            {
                u.viewed.remove(&oldest);
            }
        })?;
        Ok(())
    }

    /// Remember that `user` may open `file` with `access` (they opened someone's link to it);
    /// whether they hadn't before.
    pub(crate) fn shared(&self, user: &str, file: &str, access: Access) -> Result<bool, StoreError> {
        let new = self.update_user(user, |u| match u.shared.iter_mut().find(|s| s.file == file) {
            Some(s) => {
                s.access = s.access.max(access);
                false
            }
            None => {
                u.shared.insert(0, SharedFile { file: file.to_string(), access, at: now() });
                u.shared.truncate(MAX_SHARED);
                true
            }
        })?;
        Ok(new.unwrap_or(false))
    }

    pub(crate) fn notify(&self, user: &str, text: String, file: Option<String>) -> Result<(), StoreError> {
        let id = new_secret()?;
        self.update_user(user, |u| {
            u.notifications.insert(0, Notification { id, text, at: now(), read: false, file });
            u.notifications.truncate(MAX_NOTIFICATIONS);
        })?;
        Ok(())
    }

    pub fn notifications(&self, user: &str) -> Result<Vec<Notification>, StoreError> {
        Ok(self.user(user)?.map(|u| u.notifications).unwrap_or_default())
    }

    pub fn read_notifications(&self, user: &str) -> Result<(), StoreError> {
        self.update_user(user, |u| u.notifications.iter_mut().for_each(|n| n.read = true))?;
        Ok(())
    }

    pub fn me(&self, user: &str) -> Result<Me, StoreError> {
        let u = self.user(user)?.ok_or_else(|| StoreError::Unauthorized("Sign in again".into()))?;
        let teams = u.teams.iter().filter_map(|t| self.team_view(t, user, None).ok()).collect();
        Ok(Me { user: u.user(), teams, unread: u.notifications.iter().filter(|n| !n.read).count() })
    }

    // ---- teams ----

    pub(crate) fn team(&self, id: &str) -> Result<Option<StoredTeam>, StoreError> {
        if !valid_secret(id) {
            return Ok(None);
        }
        self.read_json(&self.dir.join(TEAMS).join(format!("{id}.json")))
    }

    fn write_team(&self, t: &StoredTeam) -> Result<(), StoreError> {
        self.write_json(&self.dir.join(TEAMS).join(format!("{}.json", t.id)), t)
    }

    /// Change team `id` under the lock.
    pub(crate) fn update_team<R>(&self, id: &str, f: impl FnOnce(&mut StoredTeam) -> Result<R, StoreError>) -> Result<R, StoreError> {
        let _g = self.guard();
        let mut t = self.team(id)?.ok_or(StoreError::NotFound)?;
        let r = f(&mut t)?;
        self.write_team(&t)?;
        Ok(r)
    }

    /// The teams `user` is in.
    pub fn teams(&self, user: &str) -> Result<Vec<Team>, StoreError> {
        Ok(self.me(user)?.teams)
    }

    /// Team `id` as `user` (a member) sees it; `counts` gives each project's file count.
    pub(crate) fn team_view(&self, id: &str, user: &str, counts: Option<&HashMap<String, u64>>) -> Result<Team, StoreError> {
        let t = self.team(id)?.ok_or(StoreError::NotFound)?;
        let role = t.role_of(user).ok_or(StoreError::NotFound)?;
        let members = t.members.iter().map(|m| Member { person: self.person(&m.user), role: m.role }).collect();
        let projects = t.projects.iter().map(|p| project_of(&t.id, p, counts.and_then(|c| c.get(&p.id).copied()).unwrap_or(0))).collect();
        Ok(Team { id: t.id, name: t.name, slug: t.slug, role, members, invites: t.invites, projects })
    }

    pub fn create_team(&self, user: &str, req: &CreateTeam) -> Result<Team, StoreError> {
        let name = clean_label(&req.name).ok_or_else(|| StoreError::Invalid("Enter the team's name".into()))?;
        let slug = if req.slug.trim().is_empty() { slug_of(&name) } else { req.slug.trim().to_lowercase() };
        if !valid_slug(&slug) {
            return Err(StoreError::Invalid("The team address takes 2–40 letters a–z, digits and dashes".into()));
        }
        if req.invites.len() > MAX_INVITES {
            return Err(StoreError::Invalid(format!("Invite at most {MAX_INVITES} people at once")));
        }
        let id = new_secret()?;
        {
            let _g = self.guard();
            let mut owner = self.user(user)?.ok_or_else(|| StoreError::Unauthorized("Sign in again".into()))?;
            if owner.teams.len() >= MAX_TEAMS {
                return Err(StoreError::Invalid(format!("You can be in at most {MAX_TEAMS} teams")));
            }
            let slugs_path = self.dir.join(TEAMS).join(SLUGS);
            let mut slugs: BTreeMap<String, String> = self.read_json(&slugs_path)?.unwrap_or_default();
            if slugs.contains_key(&slug) {
                return Err(StoreError::Conflict(format!("bezio.app/{slug} is taken. Try another address.")));
            }
            let team = StoredTeam {
                id: id.clone(),
                name,
                slug: slug.clone(),
                created: now(),
                members: vec![StoredMember { user: user.to_string(), role: Role::Owner }],
                invites: Vec::new(),
                projects: Vec::new(),
                files: Vec::new(),
            };
            slugs.insert(slug, id.clone());
            self.write_team(&team)?;
            self.write_json(&slugs_path, &slugs)?;
            owner.teams.push(id.clone());
            self.write_user(&owner)?;
        }
        if !req.invites.is_empty() {
            return self.invite(user, &id, &req.invites);
        }
        self.team_view(&id, user, None)
    }

    /// Invite people to team `id` (its owner or an editor): one with an account joins at once, the
    /// others when they sign up or in with that email.
    pub fn invite(&self, user: &str, id: &str, invites: &[Invite]) -> Result<Team, StoreError> {
        if invites.len() > MAX_INVITES {
            return Err(StoreError::Invalid(format!("Invite at most {MAX_INVITES} people at once")));
        }
        let mut cleaned = Vec::new();
        for i in invites {
            let email = clean_email(&i.email).ok_or_else(|| StoreError::Invalid(format!("{} isn't an email address", i.email.trim())))?;
            // Nobody becomes an owner by invitation.
            cleaned.push(Invite { email, role: i.role.min(Role::Editor) });
        }
        let inviter = self.person(user);
        {
            let _g = self.guard();
            let mut team = self.team(id)?.ok_or(StoreError::NotFound)?;
            match team.role_of(user) {
                Some(r) if r >= Role::Editor => {}
                Some(_) => return Err(StoreError::Forbidden("only the team's editors can invite people")),
                None => return Err(StoreError::NotFound),
            }
            let emails: BTreeMap<String, String> = self.read_json(&self.dir.join(USERS).join(EMAILS))?.unwrap_or_default();
            let invites_path = self.dir.join(INVITES);
            let mut pending: BTreeMap<String, Vec<(String, Role)>> = self.read_json(&invites_path)?.unwrap_or_default();
            for inv in cleaned {
                match emails.get(&inv.email) {
                    Some(member) if team.role_of(member).is_some() => {}
                    Some(member) => {
                        if team.members.len() >= MAX_MEMBERS {
                            return Err(StoreError::Invalid(format!("A team has at most {MAX_MEMBERS} people")));
                        }
                        team.members.push(StoredMember { user: member.clone(), role: inv.role });
                        if let Some(mut u) = self.user(member)? {
                            if !u.teams.contains(&team.id) {
                                u.teams.push(team.id.clone());
                            }
                            u.notifications.insert(
                                0,
                                Notification {
                                    id: new_secret()?,
                                    text: format!("{} added you to {}", inviter.name, team.name),
                                    at: now(),
                                    read: false,
                                    file: None,
                                },
                            );
                            u.notifications.truncate(MAX_NOTIFICATIONS);
                            self.write_user(&u)?;
                        }
                    }
                    None => {
                        let waiting = pending.entry(inv.email.clone()).or_default();
                        if !waiting.iter().any(|(t, _)| *t == team.id) {
                            waiting.push((team.id.clone(), inv.role));
                        }
                        if !team.invites.iter().any(|i| i.email == inv.email) {
                            team.invites.push(inv);
                        }
                    }
                }
            }
            self.write_json(&invites_path, &pending)?;
            self.write_team(&team)?;
        }
        self.team_view(id, user, None)
    }

    /// Put `user` in the teams that invited their email (under the lock); whether any did.
    fn join_invited(&self, user: &mut StoredUser) -> Result<bool, StoreError> {
        let path = self.dir.join(INVITES);
        let mut pending: BTreeMap<String, Vec<(String, Role)>> = self.read_json(&path)?.unwrap_or_default();
        let Some(waiting) = pending.remove(&user.email) else { return Ok(false) };
        for (team_id, role) in waiting {
            let Some(mut team) = self.team(&team_id)? else { continue };
            team.invites.retain(|i| i.email != user.email);
            if team.role_of(&user.id).is_none() && team.members.len() < MAX_MEMBERS {
                team.members.push(StoredMember { user: user.id.clone(), role });
                for owner in team.members.iter().filter(|m| m.role == Role::Owner) {
                    if let Some(mut o) = self.user(&owner.user)? {
                        o.notifications.insert(
                            0,
                            Notification {
                                id: new_secret()?,
                                text: format!("{} joined {}", user.name, team.name),
                                at: now(),
                                read: false,
                                file: None,
                            },
                        );
                        o.notifications.truncate(MAX_NOTIFICATIONS);
                        self.write_user(&o)?;
                    }
                }
            }
            if !user.teams.contains(&team.id) {
                user.teams.push(team.id.clone());
            }
            self.write_team(&team)?;
        }
        self.write_json(&path, &pending)?;
        Ok(true)
    }

    pub fn create_project(&self, user: &str, team: &str, req: &CreateProject) -> Result<Project, StoreError> {
        let name = clean_label(&req.name).ok_or_else(|| StoreError::Invalid("Enter the project's name".into()))?;
        let preset = clean_label(&req.preset).unwrap_or_default();
        let id = new_secret()?;
        self.update_team(team, |t| {
            match t.role_of(user) {
                Some(r) if r >= Role::Editor => {}
                Some(_) => return Err(StoreError::Forbidden("only the team's editors can make projects")),
                None => return Err(StoreError::NotFound),
            }
            if t.projects.len() >= MAX_PROJECTS {
                return Err(StoreError::Invalid(format!("A team has at most {MAX_PROJECTS} projects")));
            }
            let p = StoredProject { id: id.clone(), name, preset, shared: req.shared, created: now() };
            let out = project_of(&t.id, &p, 0);
            t.projects.push(p);
            Ok(out)
        })
    }

    /// The team `project` belongs to, among `user`'s teams, with `user`'s role in it.
    pub(crate) fn project_team(&self, user: &str, project: &str) -> Result<Option<(StoredTeam, Role)>, StoreError> {
        let Some(u) = self.user(user)? else { return Ok(None) };
        for t in &u.teams {
            if let Some(team) = self.team(t)?
                && team.project(project).is_some()
                && let Some(role) = team.role_of(user)
            {
                return Ok(Some((team, role)));
            }
        }
        Ok(None)
    }

    // ---- storage ----

    fn read_json<T: DeserializeOwned>(&self, path: &Path) -> Result<Option<T>, StoreError> {
        match fs::read(path) {
            Ok(b) => serde_json::from_slice(&b).map(Some).map_err(|e| StoreError::Io(format!("{}: {e}", path.display()))),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn write_json<T: Serialize>(&self, path: &Path, value: &T) -> Result<(), StoreError> {
        let json = serde_json::to_vec_pretty(value).map_err(|e| StoreError::Io(e.to_string()))?;
        write_atomic(path, &json)?;
        Ok(())
    }
}

pub(crate) fn project_of(team: &str, p: &StoredProject, files: u64) -> Project {
    Project { id: p.id.clone(), team: team.to_string(), name: p.name.clone(), preset: p.preset.clone(), shared: p.shared, created: p.created, files }
}

fn check_password(p: &str) -> Result<(), StoreError> {
    if p.chars().count() < MIN_PASSWORD {
        return Err(StoreError::Invalid(format!("Use at least {MIN_PASSWORD} characters for the password")));
    }
    if p.len() > MAX_PASSWORD {
        return Err(StoreError::Invalid(format!("Use at most {MAX_PASSWORD} characters for the password")));
    }
    Ok(())
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    s.len().is_multiple_of(2).then(|| (0..s.len()).step_by(2).filter_map(|i| s.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect())
}

fn hmac_sha256(key: &[u8], msg: &[&[u8]]) -> [u8; 32] {
    let mut k = [0u8; 64];
    if key.len() > 64 {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(k.map(|b| b ^ 0x36));
    for m in msg {
        inner.update(m);
    }
    let mut outer = Sha256::new();
    outer.update(k.map(|b| b ^ 0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

/// PBKDF2-HMAC-SHA256 with one 32-byte block (RFC 8018).
pub fn pbkdf2(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut u = hmac_sha256(password, &[salt, &1u32.to_be_bytes()]);
    let mut out = u;
    for _ in 1..iterations {
        u = hmac_sha256(password, &[&u]);
        for (o, x) in out.iter_mut().zip(u) {
            *o ^= x;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn accounts() -> (Accounts, PathBuf) {
        let dir = std::env::temp_dir().join(format!("vectorcraft-accounts-test-{}", new_secret().unwrap()));
        (Accounts::with_iterations(&dir, 3).unwrap(), dir)
    }

    #[test]
    fn pbkdf2_matches_the_published_vectors() {
        // RFC 7914 §11 and the common PBKDF2-HMAC-SHA256 test vectors.
        assert_eq!(hex(&pbkdf2(b"password", b"salt", 1)), "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b");
        assert_eq!(hex(&pbkdf2(b"password", b"salt", 2)), "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43");
        assert_eq!(hex(&pbkdf2(b"password", b"salt", 4096)), "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a");
    }

    fn sign_up(a: &Accounts, name: &str, email: &str) -> Session {
        a.sign_up(&SignUp { name: name.into(), email: email.into(), password: "correct horse".into() }).unwrap()
    }

    #[test]
    fn sign_up_in_and_out() {
        let (a, dir) = accounts();
        let s = sign_up(&a, "Daler Mustafaev", " Daler@Inexbrand.com");
        assert_eq!(s.user.email, "daler@inexbrand.com");
        assert_eq!(a.session_user(&s.token).as_deref(), Some(s.user.id.as_str()));
        let again = a.sign_up(&SignUp { name: "x".into(), email: "daler@inexbrand.com".into(), password: "12345678".into() });
        assert!(matches!(again, Err(StoreError::Conflict(_))));
        assert!(matches!(a.sign_up(&SignUp { name: "x".into(), email: "x@y.z".into(), password: "short".into() }), Err(StoreError::Invalid(_))));

        let wrong = a.sign_in(&SignIn { email: "daler@inexbrand.com".into(), password: "wrong one".into() });
        assert!(matches!(wrong, Err(StoreError::Unauthorized(_))));
        let s2 = a.sign_in(&SignIn { email: "DALER@inexbrand.com".into(), password: "correct horse".into() }).unwrap();
        assert_ne!(s2.token, s.token);
        a.sign_out(&s.token).unwrap();
        assert_eq!(a.session_user(&s.token), None);
        assert!(a.session_user(&s2.token).is_some());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn many_wrong_passwords_lock_sign_in_for_a_while() {
        let (a, dir) = accounts();
        sign_up(&a, "A", "a@b.co");
        for _ in 0..MAX_FAILURES {
            let _ = a.sign_in(&SignIn { email: "a@b.co".into(), password: "nope nope".into() });
        }
        assert_eq!(a.sign_in(&SignIn { email: "a@b.co".into(), password: "correct horse".into() }), Err(StoreError::Limited));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn teams_invite_people_now_or_when_they_sign_up() {
        let (a, dir) = accounts();
        let daler = sign_up(&a, "Daler", "daler@inexbrand.com");
        let aziz = sign_up(&a, "Aziz", "aziz@inexbrand.com");
        let req = CreateTeam {
            name: "Inexbrand".into(),
            slug: String::new(),
            invites: vec![
                Invite { email: "aziz@inexbrand.com".into(), role: Role::Editor },
                Invite { email: "sabina@inexbrand.com".into(), role: Role::Owner },
            ],
        };
        let team = a.create_team(&daler.user.id, &req).unwrap();
        assert_eq!((team.slug.as_str(), team.role), ("inexbrand", Role::Owner));
        assert_eq!(team.members.len(), 2, "Aziz has an account: in at once");
        assert_eq!(team.invites, vec![Invite { email: "sabina@inexbrand.com".into(), role: Role::Editor }], "never an owner by invitation");
        assert_eq!(a.me(&aziz.user.id).unwrap().unread, 1);
        assert!(matches!(
            a.create_team(&aziz.user.id, &CreateTeam { name: "Inexbrand".into(), slug: String::new(), invites: vec![] }),
            Err(StoreError::Conflict(_))
        ));

        let sabina = sign_up(&a, "Sabina", "Sabina@inexbrand.com");
        let me = a.me(&sabina.user.id).unwrap();
        assert_eq!(me.teams.len(), 1);
        assert_eq!(me.teams[0].members.len(), 3);
        assert!(me.teams[0].invites.is_empty());
        assert_eq!(a.notifications(&daler.user.id).unwrap()[0].text, "Sabina joined Inexbrand");

        let p = a
            .create_project(&sabina.user.id, &team.id, &CreateProject { name: " Brand  refresh ".into(), preset: "Desktop".into(), shared: true })
            .unwrap();
        assert_eq!(p.name, "Brand refresh");
        assert_eq!(a.project_team(&aziz.user.id, &p.id).unwrap().map(|(t, r)| (t.id, r)), Some((team.id.clone(), Role::Editor)));
        let stranger = sign_up(&a, "S", "s@x.co");
        assert_eq!(a.project_team(&stranger.user.id, &p.id).unwrap().map(|_| ()), None);
        assert!(matches!(
            a.create_project(&stranger.user.id, &team.id, &CreateProject { name: "x".into(), preset: String::new(), shared: true }),
            Err(StoreError::NotFound)
        ));
        let _ = fs::remove_dir_all(dir);
    }
}
