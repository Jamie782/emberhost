# Architecture

Three layers, each unaware of the one above it:

```
React interface  (src/)
   | commands and events, typed in src/services/api.ts
Tauri commands   (src-tauri/src/commands/)   thin: check input, call Core
   |
Core             (src-tauri/src/core.rs and the modules beside it)
```

`Core` does not depend on Tauri. It reports through the `EventSink` trait, so the tests run the same code the app does, without a window.

## Backend modules

| Module | Job |
| --- | --- |
| `servers/registry` | List of servers, each with a permanent id |
| `servers/lifecycle` | Starting, stopping, restarting, and watching for exits |
| `servers/install` | Create, retry, change version, duplicate |
| `servers/worlds`, `players`, `properties`, `import` | Server files that Minecraft owns |
| `processes` | Command building, console buffer, console reading |
| `providers` | Versions and downloads for each server software |
| `java` | Finding, checking and installing Java |
| `downloads` | Checked, cancellable, resumable-by-retry downloads |
| `monitoring` | CPU, memory, history |
| `backups` | Create, verify, restore, schedule, prune |
| `content` | Modrinth, Hangar, CurseForge, installed JARs |
| `networking` | Addresses, server ping, outside check, custom domains, tunnels |
| `diagnostics` | Rules that turn console output into causes and fixes |
| `filesystem` | Path checks, safe archives, atomic writes |
| `database`, `preferences`, `credentials`, `launcher`, `logging` | As named |

## Lifecycle

A server is always in one state: installing, stopped, starting, running, stopping, restarting, crashed, updating or failed. `Status::can_become` is the only place that decides which changes are allowed, so two clicks cannot start two processes.

- **Start** checks the EULA, Java, memory, port, disk space and files before anything runs. A refused start produces the same report as a crash.
- **Stop** sends the server's own stop command and waits. After the time limit, the interface asks. Only a confirmed answer ends the process.
- **Exit** is judged by what was asked for, the exit code, and what the console said. That separates a normal stop from a failed start, a crash and a forced end.
- **EmberHost itself crashing** leaves servers running. Process id and start time are stored, so the next run recognises such a server and refuses to start a second one on the same world.

Processes are started with a program and a list of arguments, never through a shell.

## Safety

- Every path from the interface is resolved inside the server's folder. Links leading outside are refused.
- Archives are checked for paths leaving the target, for links, and for size before extraction.
- Downloads use HTTPS and are compared with the publisher's checksum when there is one.
- A restore, reset or version change makes a recovery backup first.
- Tauri permissions are in `src-tauri/capabilities/default.json`. The interface has no general file or shell access.
- The CurseForge key is kept in Windows Credential Manager.
- Nothing is sent anywhere without a click. The outside connection test names the services it uses before it runs.

## Interface

`stores/app.ts` holds live state, fed by events in `hooks/useBackend.ts`. Everything that is only fetched goes through TanStack Query. Colours, radii and timing are in `styles/tokens.css`.

`dev/demo.ts` replaces the backend with sample answers for layout work. It is loaded only in development.
