export type Rgb = readonly [number, number, number];

export function channels(hex: string): Rgb {
  const at = (offset: number) =>
    parseInt(hex.slice(offset, offset + 2), 16) / 255;
  return [at(1), at(3), at(5)];
}

export function toHex(rgb: Rgb): string {
  return `#${rgb
    .map((channel) =>
      Math.round(Math.min(1, Math.max(0, channel)) * 255)
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")}`;
}
