import { useQuery } from "@tanstack/react-query";
import { api } from "@/services/api";

export const useJava = () => useQuery({ queryKey: ["java"], queryFn: api.java, staleTime: 60_000 });

export function JavaSelect({ value, onChange, auto = "Automatic (recommended)" }: { value: string; onChange: (path: string) => void; auto?: string }) {
  const java = useJava();
  const known = !value || java.data?.some((j) => j.path === value);
  return (
    <select className="input" value={value} onChange={(e) => onChange(e.target.value)}>
      <option value="">{auto}</option>
      {!known && <option value={value}>{value}</option>}
      {java.data?.map((j) => (
        <option key={j.path} value={j.path}>
          Java {j.major} ({j.version}, {j.vendor}) {j.path}
        </option>
      ))}
    </select>
  );
}
