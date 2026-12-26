import { Coffee, Info, Palette, Server, Settings2, Archive, Wrench } from "lucide-react";
import { useState } from "react";
import { Slides } from "@/components/ui/Slides";
import { useApp } from "@/stores/app";
import { About } from "./About";
import { Advanced } from "./Advanced";
import { Appearance, Backups, General, Servers } from "./Sections";
import { Java } from "./Java";

const SECTIONS = [
  { id: "general", label: "General", icon: Settings2, view: General },
  { id: "appearance", label: "Appearance", icon: Palette, view: Appearance },
  { id: "java", label: "Java", icon: Coffee, view: Java },
  { id: "servers", label: "Servers", icon: Server, view: Servers },
  { id: "backups", label: "Backups", icon: Archive, view: Backups },
  { id: "advanced", label: "Advanced", icon: Wrench, view: Advanced },
  { id: "about", label: "About", icon: Info, view: About },
];

export default function SettingsPage({ section }: { section?: string }) {
  const [id, setId] = useState(section ?? "general");
  const prefs = useApp((s) => s.prefs);
  const info = useApp((s) => s.info);
  const View = (SECTIONS.find((s) => s.id === id) ?? SECTIONS[0]).view;
  return (
    <div className="page">
      <h1 className="page-title mb-[24px]">Settings</h1>
      <div className="flex items-start gap-[30px]">
        <Slides className="!sticky top-0 w-[172px] flex-none">
          <nav className="flex flex-col gap-[2px]" aria-label="Settings sections">
            {SECTIONS.map(({ id: i, label, icon: Icon }) => (
              <button key={i} type="button" className="side-tab" aria-current={i === id ? "page" : undefined} onClick={() => setId(i)}>
                <Icon size={18} />
                {label}
              </button>
            ))}
          </nav>
        </Slides>
        <div key={id} className="tab-in min-w-0 max-w-[760px] flex-1 pb-10">
          {prefs && info && <View p={prefs} info={info} />}
        </div>
      </div>
    </div>
  );
}
