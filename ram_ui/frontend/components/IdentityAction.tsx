import type { ReactNode } from "react";
import { Icon } from "./Icon";

/** Identity text that is itself the control, with its action icon kept on the same line. */
export function IdentityAction({ children, label, icon, onClick, className = "" }: { children: ReactNode; label: string; icon: string; onClick: () => void; className?: string }) {
  return (
    <button type="button" className={`identity-action ${className}`.trim()} aria-label={label} data-tip={label} onClick={onClick}>
      <span className="identity-action-text">{children}</span>
      <Icon name={icon} />
    </button>
  );
}
