/** What the five sizes mean, in points. */
export const STROKES = [2, 3, 5, 8, 12];
export const FONTS = [14, 18, 26, 38, 56];
export const COUNTERS = [10, 13, 17, 23, 32];
export const HIGHLIGHTERS = [10, 16, 22, 32, 48];
export const BLOCKS = [6, 8, 11, 16, 24];

/** In pixels. `scale` is pixels per point. A size can be between two steps. */
export function sizeOf(sizes: number[], size: number, scale: number): number {
  const step = Math.floor(size);
  const below = sizes[step - 1];
  const above = sizes[step] ?? below;
  return (below + (above - below) * (size - step)) * scale;
}

/** The size, from 1 to 5, that `sizeOf` turns into this many pixels. */
export function sizeFrom(
  sizes: number[],
  pixels: number,
  scale: number,
): number {
  const points = pixels / scale;
  const step = sizes.findIndex((value) => value > points);
  if (step === 0) return 1;
  if (step === -1) return sizes.length;
  const below = sizes[step - 1];
  return step + (points - below) / (sizes[step] - below);
}
