import type { NetworkInfo } from "@/types";

/** The best address to hand out: a domain whose DNS works, then the saved address, then the LAN. */
export function joinAddress(n: NetworkInfo): { address: string; note: string } {
  const domain = n.domains.find((d) => d.check?.ok)?.name;
  if (domain) return { address: domain, note: "Your domain copied" };
  if (n.public_address) return { address: n.public_address, note: "Public address copied" };
  if (n.lan) return { address: n.lan, note: "Address for this network copied" };
  return { address: n.local, note: "Address for this computer copied" };
}
