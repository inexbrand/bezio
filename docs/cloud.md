# Cloud files

Documents kept on a server: saved there from the app, opened from any browser, and shared with
links that can edit or only view. People can sign up and in (email and password), set up teams,
invite teammates and keep files in projects; a share link still works without an account. Two
people saving the same file are told when the other saved first, and a file open in a live room is
edited together in real time.

## Accounts, teams and projects (Bezio Home)

The web app starts on **Sign in** (or **Create account**); *Continue without an account* goes
straight to Home with the files remembered on this device. After signing up, Home asks for a team
(name, address `bezio.app/<slug>`, teammates to invite as *Can edit* or *Can view*) and a first
project (name, canvas, shared with the team or private); both can be skipped.

| Home                     | What it lists                                                                  |
|--------------------------|--------------------------------------------------------------------------------|
| Recents                  | Files you opened or own, the last opened first; quick actions above them      |
| Community                | Files their owners published (anyone may open them to view)                    |
| Shared with me           | Files of your team's shared projects, and files you opened from someone's link |
| Drafts                   | Your files in no project                                                       |
| All projects / a project | The team's projects; a project's files                                         |
| Resources                | Templates: New Document's presets                                              |
| Trash                    | Your files in the trash: restore, or delete forever                            |

A file's menu (… or right-click): Open, Copy link, Rename, Move to (Drafts or a project), Publish
to Community, Move to trash. The bell lists notifications (someone joined your team, opened your
file from a link). The account card switches teams, makes teams and projects, and signs out; the
sun/moon switch picks the light or dark theme. **New design** makes a document and, signed in,
saves it to the cloud at once (in the project shown). Every save sends a thumbnail.

Invitations: someone with an account joins at once; anyone else joins when they sign up or in with
the invited email. Nobody becomes a team's owner by invitation. A team's *Can view* members open its
shared projects' files; *Can edit* members also save them and add files and projects.

Passwords are kept as PBKDF2-HMAC-SHA256 (310,000 rounds, random salt); sessions (90 days) and
tokens only as SHA-256 hashes. Ten wrong passwords for one email lock its sign-in for 15 minutes.
There is no password reset by email yet: whoever runs the server can remove the person's
`users/<id>.json` and their line in `users/emails.json` so they can sign up again.

## Using it (web app)

| Where                         | What                                                                       |
|-------------------------------|----------------------------------------------------------------------------|
| File › Save to Cloud          | Uploads the document as a new cloud file (or saves a new version of its own) |
| File › Save (a cloud document) | Saves a new version; if someone saved since, asks before replacing theirs |
| File › Cloud Files…           | The files used on this device: open, rename, remove, forget; open a pasted link |
| File › Share…                 | Make an edit or view link (copied at once), revoke links (owner only)      |
| Home › Cloud Files            | The last files used; a click opens one                                     |

A share link is the web app's address with `#cloud=<id>.<token>`. The token stays in the URL
fragment, which browsers never send to a server, and travels to the server only in the
`Authorization` header. The device that uploads a file keeps its owner token in browser storage
(`vectorcraft-cloud/files`); clearing site data forgets it, and with it the right to manage the file.

## Running the server

```sh
cargo build --release -p vectorcraft-server
(cd apps/vectorcraft-web && trunk build --release)        # the web app it serves
target/release/bezio-server --listen 0.0.0.0:47910 --data /srv/bezio --web dist/web
```

Then open `http://<host>:47910/`. Options: `--listen` (default `127.0.0.1:47910`), `--data`
(default `./vectorcraft-data`), `--web`, `--max-file-mb` (default 256), `--threads` (default 8).
Put it behind a TLS reverse proxy (Caddy, nginx) for anything but a local network: tokens must not
travel over plain HTTP on the internet.

A web app served from somewhere else names its server in the page's `index.html` (the API answers any
origin: tokens are never cookies):

```html
<meta name="bezio-server" content="https://cloud.example:8443">
```

People sign in to that server, and it alone gets their session. An address can't change it: a link
could otherwise send sessions and passwords to someone else's server. `?server=http://localhost:47910`
works only when the page is on the same machine too (`localhost`, `127.0.0.1` or `[::1]`), for
development. A share link may name another server (`&server=…` in its fragment); its file is opened
with the link's own token, never with the session, and takes no part in live co-editing.

## Storage

```
<data>/files/<id>/meta.json   name, version, times, the owner token's hash, share links (hashes),
                              its person, team and project, trash and Community flags
<data>/files/<id>/doc.bin     the current version, in the native format
<data>/files/<id>/thumb.png   its thumbnail (when the app sent one)
<data>/users/<id>.json        a person: name, email, password hash, files, shared files, Recents,
                              teams, notifications
<data>/users/emails.json      email → person
<data>/sessions/<hash>.json   a session: who, since when
<data>/teams/<id>.json        a team: name, address, members, invitations, projects, files
<data>/teams/slugs.json       address → team
<data>/invites.json           email → teams waiting for it
```

Writes are atomic (temporary file, then rename). Tokens are 128 random bits, kept only as SHA-256
hashes and compared in constant time. Back up the data folder as it is.

## Protocol

`crates/cloud` (`vectorcraft-cloud`): the request table, the types and share links;
`crates/cloud/src/account.rs` the accounts, teams, projects and listings (`X-Session` header).
The server: `apps/vectorcraft-server/src/store.rs` (files, who may do what) and `accounts.rs`
(people, sessions, teams, projects). Home in the app: `crates/ui-egui/src/home/`. The app side is
`crates/ui-egui/src/cloud.rs` (what to send, what answers mean); the browser does the HTTP in
`apps/vectorcraft-web/src/cloud.rs`. The desktop app has no cloud service yet: its cloud commands
are off.

## Agents (MCP)

`bezio-cli mcp --cloud http://host:47910` gives agents (Claude Code and other MCP clients) the
workspace as tools: `cloud_sign_in`, `list_teams`, `create_team`, `invite_member`, `list_projects`,
`create_project`, `list_files`, `open_cloud_file`, `save_to_cloud`, `trash_file`, `restore_file`,
`publish_file`, `move_file`, beside the drawing tools. The session stays in the MCP process's memory
(or comes from `BEZIO_SESSION`). See [mcp.md › Bezio cloud](mcp.md#bezio-cloud).

## Live co-editing

A document opened from the cloud (or shared with **Share**) joins its file's room on the server.
Everyone in the room sees the others' edits as they happen, their cursors with their names, and
their cursor chat: press `/` over the canvas, type, and press Enter (Esc closes it). The first time,
the app asks for the name shown with your cursor; click your circle beside Share to change it.
View links follow along without editing.

- The rooms listen on the next port after `--listen` (`--live ADDR` to change it); `/api/info`
  tells the apps where (`liveUrl`). Open that port in the firewall too.
- Edits go as JSON patches (`crates/cloud/src/live.rs`). The server orders them; arrays of objects
  with ids (layers and their contents) merge object by object, so two people editing different
  objects never undo each other. Each person's new objects get ids from their own range.
- Undo undoes your own steps only: the others' edits made since stay.
- A room keeps its document in memory while someone is in it. The first editor in the room saves it
  to the cloud file every 20 seconds while it changes.
- App side: `crates/ui-egui/src/live.rs`; the browser's WebSocket: `apps/vectorcraft-web/src/live.rs`;
  the server: `apps/vectorcraft-server/src/live.rs` and `ws.rs`.

## Not yet

- Live co-editing in the desktop app; encrypted (`wss://`) rooms.
- Signing in with Google, GitHub, Apple or company SSO (only email and password today); password
  reset by email; uploading a team logo.
- Emptying the trash automatically after a while; duplicating a file from Home.
- Accounts in the desktop app (it has no cloud service yet).
- Version history (the server keeps the current version only).
- Rate limits per address; run it behind a proxy that limits requests.
