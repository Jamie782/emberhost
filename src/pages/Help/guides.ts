export const GUIDES: { title: string; steps: string[] }[] = [
  {
    title: "Create your first server",
    steps: [
      "Choose New server and give it a name.",
      "Pick the software. Paper is a good choice for playing with friends. Choose Fabric or NeoForge if you want mods.",
      "Keep the latest version unless your mods need another one. Everyone who joins needs the same version.",
      "Read and accept the Minecraft EULA, then choose Install. Java is downloaded for you if it is missing.",
      "Choose Start server. The first start takes longer, because the world is being made.",
    ],
  },
  {
    title: "Join your own server",
    steps: ["Open Play Minecraft in the sidebar and choose the server.", "Copy the join address, which starts with localhost.", "In Minecraft, open Multiplayer, then Direct Connection, and paste it."],
  },
  {
    title: "Let friends join",
    steps: [
      "On the same Wi-Fi: open the server's Network tab and send them the address under Your network.",
      "Somewhere else: use a tunnel or port forwarding. Both are explained in the Network tab.",
      "Turn on the whitelist in the server's settings first, and add your friends under Players.",
      "To give out a name such as play.example.com, add it under Custom domains in the Network tab.",
      "Use the internet test in the Network tab to see whether it can really be reached.",
      "Keep EmberHost and your computer on while people play.",
    ],
  },
  {
    title: "Friends on phones or consoles",
    steps: [
      "Stop the server, open its Network tab and install Geyser and Floodgate under Bedrock cross-play.",
      "Start the server once. The Bedrock port then appears under Join addresses.",
      "Bedrock uses UDP. A tunnel or port forwarding must carry UDP for that port.",
      "Consoles do not offer an address field for every server, so those players may need an extra step described by GeyserMC.",
    ],
  },
  {
    title: "Add mods or plugins",
    steps: [
      "Paper, Purpur and Velocity use plugins, which players do not need to install.",
      "Fabric, Quilt, Forge and NeoForge use mods. Players usually need the same mods in their game.",
      "Stop the server, open its Mods or Plugins tab and choose Get more. Only matching versions are shown.",
      "If the server crashes afterwards, turn off the newest addition and start again.",
    ],
  },
  {
    title: "Back up and restore",
    steps: [
      "Open Backups on the server and choose Back up now. It works while people are playing.",
      "Turn on a schedule there to have it done for you while EmberHost is open.",
      "To restore, stop the server and choose Restore. EmberHost saves the current state first, so you can go back.",
      "Export a backup to another drive now and then, in case this computer breaks.",
    ],
  },
  {
    title: "The server is slow",
    steps: [
      "Look at ticks per second on the dashboard. 20 is perfect, and below 15 is noticeable.",
      "Lower the view distance and simulation distance in the server's settings.",
      "If memory stays close to its limit, give the server more. More than it needs does not make it faster.",
      "Paper and Purpur are usually faster than Vanilla.",
    ],
  },
  {
    title: "The server will not start",
    steps: [
      "Choose See why on the server. EmberHost recognises the common causes and suggests a fix.",
      "Port in use: stop the other server or choose another port in settings.",
      "Wrong Java: set Java to Automatic in the server's settings.",
      "Missing or incompatible mod: the report names it. Install or turn it off, then try again.",
    ],
  },
];
