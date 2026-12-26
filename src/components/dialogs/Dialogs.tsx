import type { Dialog } from "@/stores/app";
import CreateServer from "@/pages/CreateServer/CreateServer";
import { ChangeVersion } from "./ChangeVersion";
import { CloseApp } from "./CloseApp";
import { Duplicate } from "./Duplicate";
import { Eula } from "./Eula";
import { ImportServer } from "./ImportServer";
import { InstallProgress } from "./InstallProgress";
import { RestoreBackup } from "./RestoreBackup";

export default function Dialogs({ dialog: d }: { dialog: Dialog }) {
  switch (d.kind) {
    case "create":
      return <CreateServer />;
    case "import":
      return <ImportServer key={String(d.zip)} zip={d.zip} />;
    case "restore":
      return <RestoreBackup />;
    case "duplicate":
      return <Duplicate id={d.id} />;
    case "version":
      return <ChangeVersion id={d.id} />;
    case "eula":
      return <Eula id={d.id} />;
    case "progress":
      return <InstallProgress id={d.id} />;
    case "close":
      return <CloseApp live={d.live} auto={d.stop} />;
  }
}
