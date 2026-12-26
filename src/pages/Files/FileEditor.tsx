import { useQuery } from "@tanstack/react-query";
import { ArrowLeft, WandSparkles } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Editor } from "@/components/server/Editor";
import { Button, Empty, IconButton, Skeletons } from "@/components/ui";
import { useSave } from "@/hooks/useShortcuts";
import { api } from "@/services/api";
import { attempt } from "@/services/actions";
import { toError } from "@/services/backend";
import { modKey } from "@/services/native";
import { ask, toast, useApp } from "@/stores/app";
import type { Server } from "@/types";
import { isLive } from "@/utils/format";

export function FileEditor({ s, path, onClose }: { s: Server; path: string; onClose: () => void }) {
  const q = useQuery({ queryKey: ["file", s.id, path], queryFn: () => api.readFile(s.id, path), staleTime: 0, gcTime: 0 });
  const [text, setText] = useState<string | null>(null);
  const [saved, setSaved] = useState<string | null>(null);
  const original = saved ?? q.data ?? "";
  // Windows line endings are kept: the editor works with \n only.
  const crlf = original.includes("\r\n");
  const base = original.replace(/\r\n/g, "\n");
  const current = text ?? base;
  const dirty = text !== null && text !== base;
  const name = path.split("/").pop()!;

  useEffect(() => {
    useApp.setState({ dirty: dirty ? `Your changes to ${name} have not been saved.` : null });
    return () => useApp.setState({ dirty: null });
  }, [dirty, name]);

  const save = useCallback(async () => {
    if (!dirty || text === null) return;
    if (/\.(json|mcmeta)$/i.test(name))
      try {
        JSON.parse(text);
      } catch (e) {
        const r = await ask({ title: "Save with a mistake in it?", body: `This is not valid JSON, so the server may ignore or reset the file. ${toError(e).message}`, confirm: "Save anyway" });
        if (!r.ok) return;
      }
    const out = crlf ? text.replace(/\n/g, "\r\n") : text;
    if ((await attempt("The file was not saved", async () => (await api.writeFile(s.id, path, out), true))) === undefined) return;
    setSaved(out);
    toast("success", `${name} saved`, isLive(s.status) ? "Most changes apply after a restart." : undefined);
  }, [dirty, text, name, crlf, s.id, s.status, path]);
  useSave(useCallback(() => void save(), [save]));

  const close = async () => {
    if (dirty && !(await ask({ title: "Discard unsaved changes?", body: `Your changes to ${name} have not been saved.`, confirm: "Discard changes", danger: true })).ok) return;
    onClose();
  };
  const format = () => {
    try {
      setText(JSON.stringify(JSON.parse(current), null, 2) + "\n");
    } catch (e) {
      toast("error", "This is not valid JSON", toError(e).message);
    }
  };
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="mb-[10px] flex flex-none items-center gap-[10px]">
        <IconButton label="Back to files" onClick={() => void close()}>
          <ArrowLeft size={18} />
        </IconButton>
        <span className="min-w-0 flex-1 truncate font-[600]">
          {path}
          {dirty && <span className="font-[450] text-fg3"> (edited)</span>}
        </span>
        {/\.(json|mcmeta)$/i.test(name) && (
          <Button small icon={<WandSparkles size={14} />} onClick={format}>
            Format
          </Button>
        )}
        <Button small variant="primary" disabled={!dirty} title={`${modKey}+S`} onClick={() => void save()}>
          Save
        </Button>
      </div>
      {q.isPending ? (
        <Skeletons rows={8} height={24} />
      ) : q.error ? (
        <Empty title="This file cannot be edited here" body={toError(q.error).message}>
          <Button onClick={onClose}>Back to files</Button>
        </Empty>
      ) : (
        <div className="card min-h-0 flex-1 overflow-hidden rounded-[24px] py-2">
          <Editor name={path} value={current} onChange={setText} />
        </div>
      )}
    </div>
  );
}
