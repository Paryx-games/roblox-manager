import { useState } from "react";

/** Which way a page change moved through its menu, so the new page can follow. */
export function useSlideDirection(index: number): "up" | "down" | undefined {
  const [state, setState] = useState<{ index: number; direction?: "up" | "down" }>({ index });
  if (state.index !== index) setState({ index, direction: index > state.index ? "down" : "up" });
  return state.direction;
}
