/** How far a random value moves the color of a block, out of 255. */
const NOISE = 32;

/**
 * The average color of each block of the image, moved by a random amount, so
 * that the blocks do not follow from the content alone. Every block is opaque.
 */
export function mixBlocks(
  pixels: Uint8ClampedArray,
  width: number,
  height: number,
  block: number,
  seed: number,
) {
  const columns = Math.ceil(width / block);
  const rows = Math.ceil(height / block);
  const random = randomFrom(seed);
  const blocks = new Uint8ClampedArray(columns * rows * 4);
  for (let row = 0; row < rows; row++) {
    for (let column = 0; column < columns; column++) {
      const right = Math.min((column + 1) * block, width);
      const bottom = Math.min((row + 1) * block, height);
      const sum = [0, 0, 0];
      let count = 0;
      for (let y = row * block; y < bottom; y++) {
        for (let x = column * block; x < right; x++) {
          const index = (y * width + x) * 4;
          for (let part = 0; part < 3; part++)
            sum[part] += pixels[index + part];
          count++;
        }
      }
      const index = (row * columns + column) * 4;
      const noise = (random() * 2 - 1) * NOISE;
      for (let part = 0; part < 3; part++) {
        blocks[index + part] = sum[part] / count + noise;
      }
      blocks[index + 3] = 255;
    }
  }
  return { blocks, columns, rows };
}

/** Mulberry32: the same seed always gives the same values, from 0 to 1. */
function randomFrom(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let value = Math.imul(state ^ (state >>> 15), 1 | state);
    value = (value + Math.imul(value ^ (value >>> 7), 61 | value)) ^ value;
    return ((value ^ (value >>> 14)) >>> 0) / 2 ** 32;
  };
}
