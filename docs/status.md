# Status and limits

Version 0.1.0. What was tested, how, and what was not.

## Tested

On Linux, in the real app with its real backend, driving the interface or its commands:

- Creating a Paper 26.4.1 server through the wizard, with Java 25 downloaded on the way, then starting it and reading its console.
- Installing, starting, pinging and stopping current versions of Vanilla, Purpur, Fabric, Quilt, Forge, NeoForge and Velocity.
- A Minecraft client library joining Vanilla 26.1 and Paper 1.21.11: player list, operator, whitelist, message, game mode, kick, ban, playtime.
- Backups while a player is online, verification, restore, and starting again afterwards.
- EmberHost being killed while a server runs: the server survives, and the next run refuses to start a second one.
- Modrinth search, categories, dependencies, install and update check. Hangar search and install. Geyser and Floodgate install.
- Custom domains: the list and the records. The DNS check runs against a small DNS server inside the tests.
- Files, worlds, settings, duplicating, removing, crash reports, closing with a server running.

For Windows:

- The backend tests, including the process lifecycle tests, pass as Windows programs under Wine.
- The Windows program starts and opens its window under Wine.

## Not tested

- **The interface on a real Windows PC.** Wine has no WebView2, so it could not be shown there. The installer has not been run either.
- Forge and NeoForge on Windows, which use a different start file from Linux.
- Joining with the official Minecraft game.
- **Bedrock cross-play actually running.** Geyser and Floodgate install and load, but Geyser then switched itself off because the test machine could not reach the service it needs for encryption.
- Player heads, whose image host was not reachable either.
- ngrok tunnels, the outside connection test, and CurseForge. They need accounts, a key or services that were not available.
- A custom domain on the real internet. That needs a domain and its DNS records.
- Opening the official launcher and Prism Launcher.
- Windows notifications, tray and start at sign-in.
- macOS.

## Limits

- **CurseForge** needs your own API key.
- **playit.gg** runs as its own program. EmberHost only stores the address it gives you.
- **Custom domains** need DNS records that you create at your domain provider. EmberHost shows and checks them but cannot create them.
- **Ping per player** is unavailable: servers do not report it outside the game.
- **TPS** is reported only by Paper and Purpur. Fabric, Quilt, Forge, NeoForge and Vanilla from 1.20.3 report milliseconds per tick.
- **Update checks for mods** cover files that Modrinth knows.
- **Scheduled backups** run only while EmberHost is open.
- **Language** is English only.
- **The installer is not signed**, so SmartScreen warns about it.
