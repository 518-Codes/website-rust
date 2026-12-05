// JSON requests from the post editor. They send the CSRF token from the root view's meta tag, read
// each time because it changes when the member logs in again.
import { prepareImage, putFile, type UploadTarget } from '../uploads';

export class ApiError extends Error {
    constructor(
        message: string,
        public status: number,
        public errors: Record<string, string[]> = {},
    ) {
        super(message);
    }
}

function csrfToken(): string {
    return document.querySelector<HTMLMetaElement>('meta[name="csrf-token"]')?.content ?? '';
}

export async function api<T>(method: 'POST' | 'PUT' | 'DELETE', url: string, body?: unknown): Promise<T> {
    const isForm = body instanceof FormData;
    const response = await fetch(url, {
        method,
        headers: {
            Accept: 'application/json',
            'X-CSRF-TOKEN': csrfToken(),
            ...(isForm || body === undefined ? {} : { 'Content-Type': 'application/json' }),
        },
        body: isForm ? body : body === undefined ? undefined : JSON.stringify(body),
    });

    if (response.ok) {
        return (await response.json()) as T;
    }

    const data = (await response.json().catch(() => ({}))) as { message?: string; errors?: Record<string, string[]> };
    const first = Object.values(data.errors ?? {})[0]?.[0];
    const message =
        response.status === 429
            ? 'Slow down a little. Try again in a minute.'
            : response.status === 419
              ? 'Your session expired. Reload the page.'
              : (first ?? data.message ?? `Something went wrong (${response.status}).`);
    throw new ApiError(message, response.status, data.errors);
}

export type UploadedImage = { path: string; url: string };

/** Shrinks the image in the browser, sends it to the bucket with a URL the app signed, and has the app check it. */
export async function uploadImage(file: File): Promise<UploadedImage> {
    const image = await prepareImage(file, { maxWidth: 2400, keepTransparency: true });
    const target = await api<UploadTarget>('POST', '/posts/image-uploads', { content_type: image.contentType });
    await putFile(target, image.blob);

    return api<UploadedImage>('POST', '/posts/images', { path: target.path });
}
