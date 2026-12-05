import type { ReactNode } from "react";
import { CopyGlyph, useCopyFeedback } from "./Feedback";
import { Icon } from "./Icon";

type IdentityActionProps = {
  children: ReactNode;
  label: string;
  className?: string;
  /** Shows the word beside the tick, for rows with room to spare. */
  confirm?: boolean;
} & (
  | { icon: string; onClick: () => void; onCopy?: never }
  | { icon?: never; onClick?: never; onCopy: () => Promise<boolean> }
);

/** Identity text that is itself the control, with its action icon kept on the same line. */
export function IdentityAction({ children, label, icon, onClick, onCopy, className = "", confirm = false }: IdentityActionProps) {
  const [copied, run] = useCopyFeedback();
  return (
    <button type="button" className={`identity-action ${copied ? "is-copied" : ""} ${className}`.trim()} aria-label={label} data-tip={copied ? undefined : label} onClick={onCopy ? () => void run(onCopy) : onClick}>
      <span className="identity-action-text">{children}</span>
      {onCopy ? <CopyGlyph copied={copied} /> : <Icon name={icon!} />}
      <span className={confirm ? "identity-action-copied" : "sr-only"} role="status">{copied ? "Copied!" : ""}</span>
    </button>
  );
}
