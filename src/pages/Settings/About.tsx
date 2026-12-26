import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Button, Modal, Row, Skeletons } from "@/components/ui";
import { Logo } from "@/components/ui/Logo";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { native } from "@/services/native";
import { navigate, toast } from "@/stores/app";
import type { UpdateInfo } from "@/types";
import type { SectionProps } from "./Sections";

export function About({ info }: SectionProps) {
  const [licences, setLicences] = useState(false);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const check = async () => {
    const u = await attempt("The update check did not work", api.checkUpdates);
    if (!u) return;
    setUpdate(u);
    if (!u.newer) toast("success", "EmberHost is up to date");
  };
  return (
    <>
      <div className="mb-6 flex items-center gap-[18px]">
        <Logo size={64} />
        <div>
          <div className="text-[25px] font-[680] tracking-[-0.025em]">EmberHost</div>
          <div className="text-fg2">Your servers. Your machine. Your rules.</div>
        </div>
      </div>
      <div className="stack">
        <Row title="Version" hint={`${info.version}, built for ${info.target}`}>
          {update?.newer && update.url ? (
            <Button small variant="primary" onClick={() => void native.openExternal(update.url!)}>
              Get {update.latest}
            </Button>
          ) : (
            <Button small disabled={!info.update_feed} title={info.update_feed ? undefined : "This build has no update source"} onClick={() => void check()}>
              Check for updates
            </Button>
          )}
        </Row>
        <Row title="Documentation" hint="Guides for playing with friends, mods, backups and problems.">
          <Button small onClick={() => void navigate({ page: "help" })}>
            Open
          </Button>
        </Row>
        <Row title="Open-source licences" hint="EmberHost is free software under the MIT licence, built on the work of others.">
          <Button small onClick={() => setLicences(true)}>
            View
          </Button>
        </Row>
      </div>
      <h2 className="mt-7 mb-2 text-[17px] font-[640]">Credits</h2>
      <p className="text-fg2">
        Made with Tauri, Rust, React, Lucide icons, and the Inter and JetBrains Mono typefaces. Server software comes from Mojang, PaperMC, PurpurMC, FabricMC, QuiltMC, NeoForged and Minecraft Forge. Java comes from Eclipse Temurin. Mods and plugins come
        from Modrinth, Hangar, CurseForge and GeyserMC.
      </p>
      <p className="mt-3 text-[13.5px] text-fg3">EmberHost is not an official Minecraft product. It is not approved by or associated with Mojang or Microsoft.</p>
      {licences && <Licences onClose={() => setLicences(false)} />}
    </>
  );
}

function Licences({ onClose }: { onClose: () => void }) {
  const q = useQuery({ queryKey: ["licences"], queryFn: async () => (await fetch("/licences.txt")).text(), staleTime: Infinity });
  return (
    <Modal title="Open-source licences" width={760} onClose={onClose}>
      {q.isPending ? <Skeletons /> : <pre className="selectable m-0 font-mono text-[12px] whitespace-pre-wrap text-fg2 [content-visibility:auto]">{q.data ?? "The licence list could not be loaded."}</pre>}
    </Modal>
  );
}
