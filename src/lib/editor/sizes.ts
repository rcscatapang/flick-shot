/** What the five sizes mean, in points. */
export const STROKES = [2, 3, 5, 8, 12];
export const FONTS = [14, 18, 26, 38, 56];
export const COUNTERS = [10, 13, 17, 23, 32];
export const HIGHLIGHTERS = [10, 16, 22, 32, 48];
export const BLOCKS = [6, 8, 11, 16, 24];

/** In pixels. `scale` is pixels per point. */
export function sizeOf(sizes: number[], size: number, scale: number): number {
  return sizes[size - 1] * scale;
}
