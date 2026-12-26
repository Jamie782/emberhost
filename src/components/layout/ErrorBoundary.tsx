import { Component, type ReactNode } from "react";
import { Button, Empty } from "@/components/ui";

/** Keeps the sidebar and window controls usable if one page fails. */
export class ErrorBoundary extends Component<{ children: ReactNode }, { error: Error | null }> {
  state = { error: null as Error | null };
  static getDerivedStateFromError(error: Error) {
    return { error };
  }
  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className="page">
        <Empty title="This page stopped working" body={`Your servers are not affected. ${this.state.error.message}`}>
          <Button variant="primary" onClick={() => this.setState({ error: null })}>
            Try again
          </Button>
        </Empty>
      </div>
    );
  }
}
