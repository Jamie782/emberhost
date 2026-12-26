# EmberHost

**Your servers. Your machine. Your rules.**

EmberHost creates, runs and looks after Minecraft servers on your own computer. It is free, has no accounts and no ads, and works offline once the downloads are done.

Windows 10 and 11 come first. The code also builds for Linux and has macOS settings, but there are no tested packages for those yet.

## What it does

- **Creates servers** in six steps: Vanilla, Paper, Purpur, Fabric, Quilt, Forge, NeoForge, Velocity, or your own JAR. Versions come live from each project. The right Java is downloaded when it is missing.
- **Runs them** as real processes, with a live console, commands, CPU, memory, players, TPS and MSPT.
- **Stops them properly.** A server is asked to save and stop. EmberHost never ends one by force without asking you.
- **Explains crashes** in plain words, with the lines that gave it away.
- **Manages** players, files, worlds, mods and plugins, backups, and every common setting.
- **Helps friends join**: network addresses, a real connection test, optional ngrok tunnels, custom domains with DNS checking, and Bedrock cross-play.

## Install on Windows

Run `EmberHost_0.1.0_x64-setup.exe`. It installs for your user only, so it does not need an administrator.

The installer is not code-signed, so Windows SmartScreen will warn about it. Signing needs a certificate; see [Building](docs/building.md#code-signing).

If WebView2 is missing (it is part of Windows 11 and current Windows 10), the installer downloads it from Microsoft.

## Where things are kept

| What | Where on Windows |
| --- | --- |
| Servers | `C:\Users\you\EmberHost\servers` |
| Backups | `C:\Users\you\EmberHost\backups` |
| App data, log and downloaded Java | `%LOCALAPPDATA%\app.emberhost.desktop` (shown in Settings, Advanced) |

Uninstalling EmberHost leaves your servers and backups alone. If you tick "Delete the application data", EmberHost forgets its list of servers, but their files stay.

## Develop

```bash
npm ci
```

```bash
npm run app
```

`npm run demo` shows the interface in a browser with sample servers. That data exists only in development and is not in release builds.

- [Building and prerequisites](docs/building.md)
- [Architecture](docs/architecture.md)
- [What is limited, and what has been tested](docs/status.md)

## Licence

MIT. Licences of the included packages are in `public/licences.txt` and in the app under Settings, About.

EmberHost is not an official Minecraft product. It is not approved by or associated with Mojang or Microsoft. Minecraft server files are downloaded from their publishers and are never redistributed.
