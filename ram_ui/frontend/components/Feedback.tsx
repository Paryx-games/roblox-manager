import { useEffect, useRef, useState, type MouseEvent, type ReactNode } from "react";
import { Icon } from "./Icon";

const copiedDuration = 1600;

/** Runs a copy action and holds the confirmation for a moment when it succeeds. */
export function useCopyFeedback(): [boolean, (copy: () => Promise<boolean>) => Promise<void>] {
  const [copied, setCopied] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  const pending = useRef(false);
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      window.clearTimeout(timer.current);
    };
  }, []);
  async function run(copy: () => Promise<boolean>) {
    if (pending.current) return;
    pending.current = true;
    try {
      if (!(await copy()) || !mounted.current) return;
      setCopied(true);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setCopied(false), copiedDuration);
    } finally {
      pending.current = false;
    }
  }
  return [copied, run];
}

/** The copy icon, swapped for a tick that draws itself in once copied. */
export function CopyGlyph({ copied, icon = "copy" }: { copied: boolean; icon?: string }) {
  return copied
    ? <span className="copy-glyph is-copied"><Icon name="check" tone="current-color" /></span>
    : <span className="copy-glyph"><Icon name={icon} /></span>;
}

/** Sits beside the label of a field that saves itself, so an edit never looks finished before it is. */
export function FieldSaveState({ dirty, saving, saved }: { dirty: boolean; saving: boolean; saved: boolean }) {
  return (
    <span className={`field-save-state ${saved && !dirty ? "is-saved" : ""}`.trim()} role="status">
      {saving ? "Saving..." : dirty ? "Not saved - press Enter" : saved ? <><Icon name="check" tone="current-color" />Saved</> : null}
    </span>
  );
}

type CopyButtonProps = {
  /** Resolves true when the value reached the clipboard. Report failures yourself. */
  onCopy: () => Promise<boolean>;
  /** Accessible name, and the tooltip unless `tip` is given. */
  label: string;
  tip?: string;
  className?: string;
  disabled?: boolean;
  /** Visible content. Omit it for an icon-only button. */
  children?: ReactNode;
  glyph?: "start" | "end";
  /** Swaps the visible label for "Copied!" too. The tick alone is the default. */
  confirm?: boolean;
};

export function CopyButton({ onCopy, label, tip, className = "account-button", disabled, children, glyph = "start", confirm = false }: CopyButtonProps) {
  const [copied, run] = useCopyFeedback();
  const iconOnly = children === undefined;
  const mark = <CopyGlyph copied={copied} />;
  return (
    <button
      type="button"
      className={`${className} ${copied ? "is-copied" : ""}`.trim()}
      aria-label={label}
      data-tip={iconOnly ? tip ?? label : tip}
      disabled={disabled}
      onClick={(event: MouseEvent) => {
        event.stopPropagation();
        void run(onCopy);
      }}
    >
      {glyph === "start" && mark}
      {!iconOnly && !confirm && children}
      {!iconOnly && confirm && <span className="copy-label">
        <span aria-hidden={copied}>{children}</span>
        <span aria-hidden={!copied}>Copied!</span>
      </span>}
      {glyph === "end" && mark}
      <span className="sr-only" role="status">{copied ? "Copied!" : ""}</span>
    </button>
  );
}

/** The refresh icon, spinning while work runs and always finishing its turn. */
export function RefreshIcon({ spinning, tone }: { spinning: boolean; tone?: "image" | "current-color" }) {
  const [turning, setTurning] = useState(spinning);
  useEffect(() => {
    if (spinning) setTurning(true);
  }, [spinning]);
  return (
    <span className={`refresh-icon ${spinning || turning ? "is-spinning" : ""}`} onAnimationIteration={() => { if (!spinning) setTurning(false); }}>
      <Icon name="refresh" tone={tone} />
    </span>
  );
}
