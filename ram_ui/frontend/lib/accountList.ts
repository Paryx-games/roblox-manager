import type { MouseEvent } from "react";
import type { AccountSummary } from "./ipc";

export type AccountGroupData = {
  name: string;
  tone: "primary" | "secondary";
  accounts: AccountSummary[];
  color: string;
};

export type AccountSelectionEvent = Pick<
  MouseEvent<HTMLDivElement>,
  "ctrlKey" | "metaKey"
>;

export type DropPosition = "before" | "after";

export type DropIndicator = {
  kind: "account" | "group";
  id: number | string;
  position: DropPosition;
};

export function setTransparentDragImage(dataTransfer: DataTransfer) {
  const canvas = document.createElement("canvas");
  canvas.width = 1;
  canvas.height = 1;
  dataTransfer.setDragImage(canvas, 0, 0);
}

export function parseCookies(value: string) {
  return value
    .split(/[\n,;\t]+/)
    .map((cookie) => cookie.trim())
    .filter(Boolean);
}

export type BulkImportResult = {
  index: number;
  status: "added" | "failed";
  message?: string;
};
