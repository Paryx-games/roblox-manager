import { Component, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Icon } from "./Icon";

/** Keeps a render failure from leaving an empty window with no way to move, reload or close it. */
export class ErrorBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="flex h-screen min-h-0 flex-col overflow-hidden bg-canvas text-primary">
        <header
          className="titlebar"
          onMouseDown={(event) => {
            if (event.button === 0) void getCurrentWindow().startDragging();
          }}
        >
          <span className="titlebar-logo" aria-label="Roblox Manager"><Icon name="feather" /></span>
          <div className="window-controls" aria-label="Window controls">
            <button
              className="window-button window-button-close"
              type="button"
              aria-label="Close"
              onMouseDown={(event) => event.stopPropagation()}
              onClick={() => void getCurrentWindow().close()}
            >
              <Icon name="close" />
            </button>
          </div>
        </header>
        <main className="app-failure" role="alert">
          <h1>RM ran into a problem</h1>
          <p>This screen stopped working. Your saved accounts and running Roblox clients are not affected.</p>
          <p>Reload RM to carry on. Anything you had typed but not saved is lost. If it happens again, close RM and open it again.</p>
          <button className="account-button primary" type="button" autoFocus onClick={() => location.reload()}>
            <Icon name="refresh" />
            Reload RM
          </button>
        </main>
      </div>
    );
  }
}
