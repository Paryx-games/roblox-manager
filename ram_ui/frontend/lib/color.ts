export type Rgb = [number, number, number];

export function rgbToHex(color: Rgb) {
  return `#${color.map((value) => value.toString(16).padStart(2, "0")).join("")}`;
}

export function hexToRgb(value: string): Rgb | null {
  const match = /^#([\da-f]{6})$/i.exec(value);
  if (!match) return null;
  return [
    Number.parseInt(match[1].slice(0, 2), 16),
    Number.parseInt(match[1].slice(2, 4), 16),
    Number.parseInt(match[1].slice(4, 6), 16),
  ];
}
