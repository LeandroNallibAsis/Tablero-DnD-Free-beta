const CONTROL_CHARS_RE = /[\u0000-\u001f\u007f]/;
const SAFE_RASTER_DATA_URI_RE =
  /^data:image\/(?:png|jpeg|jpg|webp|gif)(?:;charset=[a-z0-9._-]+)?;base64,(?=[a-z0-9+/=\s]*[a-z0-9+/])[a-z0-9+/=\s]+$/i;
const SAFE_AUDIO_DATA_URI_RE =
  /^data:audio\/(?:mpeg|mp3|ogg|wav|webm|aac|flac)(?:;charset=[a-z0-9._-]+)?;base64,(?=[a-z0-9+/=\s]*[a-z0-9+/])[a-z0-9+/=\s]+$/i;
const HAS_SCHEME_RE = /^[a-z][a-z0-9+.-]*:/i;

const HTML_ESCAPE_MAP: Record<string, string> = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&#39;',
};

/**
 * Escapes HTML special characters so untrusted values render literally.
 */
export function escapeHtml(value: unknown): string {
  if (value === null || value === undefined) return '';
  return String(value).replace(/[&<>"']/g, (ch) => HTML_ESCAPE_MAP[ch] ?? ch);
}

function sanitizeUrlWithDataPattern(
  rawUrl: string | null | undefined,
  dataPattern: RegExp
): string | null {
  if (typeof rawUrl !== 'string') return null;
  const trimmed = rawUrl.trim();
  if (!trimmed || CONTROL_CHARS_RE.test(trimmed)) return null;

  if (trimmed.startsWith('/')) {
    // Reject protocol-relative URLs like //evil.example/asset.png or /\evil.example/asset.png
    if (trimmed.startsWith('//') || trimmed.includes('\\')) return null;
    return trimmed;
  }

  if (trimmed.startsWith('./') || trimmed.startsWith('../')) {
    if (trimmed.includes('\\')) return null;
    return trimmed;
  }

  if (/^data:/i.test(trimmed)) {
    return dataPattern.test(trimmed) ? trimmed : null;
  }

  if (!HAS_SCHEME_RE.test(trimmed)) {
    return null;
  }

  try {
    const parsed = new URL(trimmed);
    if (parsed.protocol === 'https:' || parsed.protocol === 'http:') {
      return parsed.toString();
    }
  } catch {
    return null;
  }

  return null;
}

/**
 * Validates and normalizes image/map/avatar media URLs.
 * Allows https:, http:, safe relative paths, and base64 raster data URIs.
 */
export function sanitizeMediaUrl(rawUrl: string | null | undefined): string | null {
  return sanitizeUrlWithDataPattern(rawUrl, SAFE_RASTER_DATA_URI_RE);
}

/**
 * Returns true if the given media URL passes sanitizeMediaUrl.
 */
export function isSafeMediaUrl(rawUrl: string | null | undefined): boolean {
  return sanitizeMediaUrl(rawUrl) !== null;
}

/**
 * Validates and normalizes custom audio URLs.
 * Allows https:, http:, safe relative paths, and base64 audio data URIs.
 */
export function sanitizeAudioUrl(rawUrl: string | null | undefined): string | null {
  return sanitizeUrlWithDataPattern(rawUrl, SAFE_AUDIO_DATA_URI_RE);
}
