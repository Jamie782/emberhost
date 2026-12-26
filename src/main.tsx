import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import "./styles/index.css";

const client = new QueryClient({ defaultOptions: { queries: { retry: false, refetchOnWindowFocus: false, staleTime: 5_000, networkMode: "always" }, mutations: { networkMode: "always" } } });

async function start() {
  // The reference fixture exists in development builds only and is never bundled.
  if (import.meta.env.DEV && new URLSearchParams(location.search).has("demo")) (await import("./dev/demo")).install();
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <QueryClientProvider client={client}>
        <App />
      </QueryClientProvider>
    </StrictMode>,
  );
}
void start();
