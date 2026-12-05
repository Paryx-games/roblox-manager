import { useRef } from "react";
import { parseCookies, type BulkImportResult } from "../lib/accountList";
import { Icon } from "./Icon";
import { Popup } from "./Popup";

type Props = {
  isClosing: boolean;
  busy: boolean;
  browserPending: boolean;
  overlayVisible: boolean;
  onClose: () => void;
  onBrowserLogin: () => void;
  cookie: string;
  onCookieChange: (value: string) => void;
  onSubmit: () => void;
  error: string | null;
  forceUsername: string;
  onForceUsernameChange: (value: string) => void;
  onForceAdd: () => void;
  bulkInput: string;
  onBulkInputChange: (value: string) => void;
  bulkFileName: string;
  onBulkFile: (contents: string, name: string) => void;
  onBulkFileError: () => void;
  onImport: () => void;
  progress: [number, number] | null;
  results: BulkImportResult[];
};

export function AddAccountDialog({ isClosing, busy, browserPending, overlayVisible, onClose, onBrowserLogin, cookie, onCookieChange, onSubmit, error, forceUsername, onForceUsernameChange, onForceAdd, bulkInput, onBulkInputChange, bulkFileName, onBulkFile, onBulkFileError, onImport, progress, results }: Props) {
  const fileInput = useRef<HTMLInputElement>(null);
  return (
    <Popup
      className={`add-account-modal ${browserPending ? "is-browser-pending" : ""}`}
      backdropClassName="add-account-modal-backdrop"
      isClosing={isClosing}
      labelledBy="add-account-title"
      busy={browserPending}
      onClose={onClose}
    >
      <div className="add-account-modal-header">
        <div>
          <h2 id="add-account-title">Add account</h2>
          <p>Log in or paste a cookie. Adding an existing account updates its login and keeps its alias, group, pin and order.</p>
        </div>
        <button
          className="icon-button"
          type="button"
          aria-label="Close add account dialog"
          data-tip="Close"
          onClick={onClose}
        >
          <Icon name="close" />
        </button>
      </div>
      <div className="add-account-modal-body">
        <button
          className="account-button"
          type="button"
          disabled={busy}
          onClick={onBrowserLogin}
        >
          <Icon name="browser" />
          Log in with browser
        </button>
        <div className="account-form-divider">Or paste a cookie</div>
        <label htmlFor="account-cookie">Roblox security cookie</label>
        <input
          id="account-cookie"
          type="password"
          value={cookie}
          onChange={(event) => onCookieChange(event.target.value)}
          placeholder="Paste cookie to validate"
          autoComplete="off"
        />
        <button
          className="account-button account-status-button primary"
          type="button"
          disabled={!cookie || busy}
          onClick={onSubmit}
        >
          Validate and add account
        </button>
        {error && (
          <div className="add-account-recovery">
            <strong>{error}</strong>
            <label htmlFor="force-add-username">
              Roblox username for unvalidated account
            </label>
            <input
              id="force-add-username"
              value={forceUsername}
              onChange={(event) =>
                onForceUsernameChange(event.target.value)
              }
              placeholder="Username"
              autoComplete="off"
            />
            <button
              className="account-button"
              type="button"
              disabled={!forceUsername.trim() || busy}
              onClick={onForceAdd}
            >
              Add anyway
            </button>
          </div>
        )}
        <div className="account-form-divider">Bulk import</div>
        <textarea
          value={bulkInput}
          onChange={(event) => onBulkInputChange(event.target.value)}
          placeholder="Paste one cookie per line, comma-separated, or load a text file"
          rows={4}
          disabled={busy}
        />
        <div className="account-file-selection">
          <button
            className="account-button"
            type="button"
            disabled={busy}
            aria-describedby="bulk-file-selection"
            onClick={() => fileInput.current?.click()}
          >
            Choose file
          </button>
          <span id="bulk-file-selection" role="status">
            {bulkFileName || "No file chosen"}
          </span>
        </div>
        <input
          ref={fileInput}
          hidden
          type="file"
          accept=".txt,.csv,.tsv,text/plain,text/csv"
          disabled={busy}
          onChange={(event) => {
            const file = event.target.files?.[0];
            if (file) {
              void file.text().then((contents) => {
                onBulkFile(contents, file.name);
              }).catch(onBulkFileError);
            }
            event.currentTarget.value = "";
          }}
        />
        <button
          className="account-button account-status-button"
          type="button"
          disabled={
            !parseCookies(bulkInput).length || busy
          }
          onClick={onImport}
        >
          Import {parseCookies(bulkInput).length} account(s)
        </button>
        {progress && (
          <span className="account-form-progress">
            Processed {progress[0]} of {progress[1]}...
          </span>
        )}
        {!progress && results.length > 0 && (
          <ul
            className="account-form-results"
            aria-label="Bulk import results"
          >
            {results.map((result) => (
              <li key={result.index}>
                <span
                  className={
                    result.status === "added"
                      ? "result-success"
                      : "result-failure"
                  }
                >
                  Cookie {result.index}: {result.status}
                </span>
                {result.message && <span>{result.message}</span>}
              </li>
            ))}
          </ul>
        )}
      </div>
      {overlayVisible && (
        <div
          className={`add-account-browser-overlay ${
            browserPending ? "" : "is-fading-out"
          }`}
          role="status"
        >
          <span className="add-account-spinner" aria-hidden="true" />
          <span>Waiting for browser login...</span>
        </div>
      )}
    </Popup>
  );
}
