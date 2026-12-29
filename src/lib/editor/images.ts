/** Images that annotations use, by their data address. Each one loads once. */
const images = new Map<string, HTMLImageElement>();

/** Drawing cannot wait, so an image has to load before it is in a document. */
export async function loadImage(source: string): Promise<HTMLImageElement> {
  const known = images.get(source);
  if (known) return known;
  const image = new Image();
  image.src = source;
  await image.decode();
  images.set(source, image);
  return image;
}

export function loadedImage(source: string): HTMLImageElement | undefined {
  return images.get(source);
}

export function readAsDataUrl(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as string);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}
