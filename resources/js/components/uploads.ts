// Photos go from the browser straight to the bucket. Before that, the browser shrinks each photo on a
// canvas, which turns it into a new image with no metadata (a phone's GPS position is gone) and
// the rotation its EXIF asked for already applied. The app issues the keys the files are sent to and
// checks what arrived when the photo is saved.

export const SUPPORTED_FORMATS = 'JPEG, PNG, GIF, or WebP';

/** The largest photo the browser opens, since it decodes the whole thing in memory. */
export const MAX_SOURCE_BYTES = 60 * 1024 * 1024;

const JPEG_QUALITY = 0.85;

/** The most the app takes of a PNG; a bigger one is sent as a JPEG instead. */
const MAX_PNG_BYTES = 9 * 1024 * 1024;

export class UnreadableImage extends Error {}

export type PreparedImage = {
    blob: Blob;
    contentType: 'image/jpeg' | 'image/png';
    width: number;
    height: number;
    /** A small version of the photo, when one was asked for. */
    thumbnail: Blob | null;
};

type Options = {
    maxWidth: number;
    thumbnailWidth?: number;
    /** Keep a photo's transparency as a PNG, rather than flattening it to a JPEG. */
    keepTransparency?: boolean;
};

export function unreadableMessage(file: File): string {
    const heic = /\.hei[cf]$/i.test(file.name) || /image\/hei[cf]/.test(file.type);
    const tip = heic
        ? ' HEIC photos from an iPhone open in Safari; in other browsers, export the photo as a JPEG first.'
        : '';

    return `${file.name} can't be opened here. Use a ${SUPPORTED_FORMATS} photo.${tip}`;
}

export async function prepareImage(file: File, options: Options): Promise<PreparedImage> {
    if (file.size > MAX_SOURCE_BYTES) {
        throw new UnreadableImage(`${file.name} is larger than ${MAX_SOURCE_BYTES / 1024 / 1024} MB.`);
    }

    const source = await decode(file);
    try {
        const canvas = draw(source.image, source.width, source.height, options.maxWidth, !options.keepTransparency);
        const transparent = options.keepTransparency === true && hasTransparency(canvas);
        let encoded = transparent ? await encode(canvas, 'image/png') : null;
        if (encoded === null || encoded.size > MAX_PNG_BYTES) {
            const flat = transparent ? draw(source.image, source.width, source.height, options.maxWidth, true) : canvas;
            encoded = await encode(flat, 'image/jpeg');
        }
        const thumbnail =
            options.thumbnailWidth === undefined
                ? null
                : await encode(draw(canvas, canvas.width, canvas.height, options.thumbnailWidth, true), 'image/jpeg');

        return {
            blob: encoded,
            contentType: encoded.type === 'image/png' ? 'image/png' : 'image/jpeg',
            width: canvas.width,
            height: canvas.height,
            thumbnail,
        };
    } finally {
        source.release();
    }
}

type Decoded = { image: CanvasImageSource; width: number; height: number; release: () => void };

/** Opens the file with its EXIF rotation applied. An `<img>` is the fallback, which Safari uses for HEIC. */
async function decode(file: File): Promise<Decoded> {
    if (typeof createImageBitmap === 'function') {
        try {
            const bitmap = await createImageBitmap(file, { imageOrientation: 'from-image' });
            return { image: bitmap, width: bitmap.width, height: bitmap.height, release: () => bitmap.close() };
        } catch {
            // Fall through to an <img>, which can open more kinds of file.
        }
    }

    const url = URL.createObjectURL(file);
    try {
        const image = new Image();
        image.src = url;
        await image.decode();
        if (image.naturalWidth === 0 || image.naturalHeight === 0) throw new Error('empty');

        return {
            image,
            width: image.naturalWidth,
            height: image.naturalHeight,
            release: () => URL.revokeObjectURL(url),
        };
    } catch {
        URL.revokeObjectURL(url);
        throw new UnreadableImage(unreadableMessage(file));
    }
}

function draw(image: CanvasImageSource, width: number, height: number, maxWidth: number, flatten: boolean) {
    const scale = Math.min(1, maxWidth / width);
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(width * scale));
    canvas.height = Math.max(1, Math.round(height * scale));

    const context = canvas.getContext('2d');
    if (!context) throw new UnreadableImage('This browser can not resize photos.');
    if (flatten) {
        context.fillStyle = '#fff';
        context.fillRect(0, 0, canvas.width, canvas.height);
    }
    context.imageSmoothingQuality = 'high';
    context.drawImage(image, 0, 0, canvas.width, canvas.height);

    return canvas;
}

function hasTransparency(canvas: HTMLCanvasElement): boolean {
    const pixels = canvas.getContext('2d')?.getImageData(0, 0, canvas.width, canvas.height).data;
    if (!pixels) return false;
    for (let alpha = 3; alpha < pixels.length; alpha += 4) {
        if (pixels[alpha] < 255) return true;
    }

    return false;
}

function encode(canvas: HTMLCanvasElement, type: 'image/jpeg' | 'image/png'): Promise<Blob> {
    return new Promise((resolve, reject) => {
        canvas.toBlob(
            (blob) =>
                blob?.type === type
                    ? resolve(blob)
                    : reject(new UnreadableImage('This browser could not prepare the photo.')),
            type,
            type === 'image/jpeg' ? JPEG_QUALITY : undefined,
        );
    });
}

/** Where to send a file, as the app signed it. */
export type UploadTarget = { path: string; url: string; method: string; headers: Record<string, string> };

/** Sends the file to the bucket. `onProgress` gets the bytes sent so far. */
export function putFile(target: UploadTarget, blob: Blob, onProgress?: (sent: number) => void): Promise<void> {
    return new Promise((resolve, reject) => {
        const request = new XMLHttpRequest();
        request.open(target.method, target.url);
        for (const [name, value] of Object.entries(target.headers)) request.setRequestHeader(name, value);
        request.upload.onprogress = (event) => onProgress?.(event.loaded);
        request.onload = () =>
            request.status >= 200 && request.status < 300
                ? resolve()
                : reject(new Error(`The upload failed (${request.status}).`));
        request.onerror = () => reject(new Error('The upload failed. Check your connection and try again.'));
        request.send(blob);
    });
}

/** A JSON `POST` that fails with the first validation message the app gives. */
export async function postJson<T>(url: string, body: unknown): Promise<T> {
    const response = await fetch(url, {
        method: 'POST',
        headers: {
            Accept: 'application/json',
            'Content-Type': 'application/json',
            'X-CSRF-TOKEN': document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '',
        },
        body: JSON.stringify(body),
    });
    if (response.ok) return (await response.json()) as T;

    const data = (await response.json().catch(() => ({}))) as { message?: string; errors?: Record<string, string[]> };
    const first = Object.values(data.errors ?? {})[0]?.[0];
    throw new Error(
        response.status === 429
            ? 'Slow down a little. Try again in a minute.'
            : response.status === 419
              ? 'Your session expired. Reload the page.'
              : (first ?? data.message ?? `Something went wrong (${response.status}).`),
    );
}
