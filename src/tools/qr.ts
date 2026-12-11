/**
 * Qué se puede hacer con el texto de un QR, del lado seguro.
 *
 * El contenido de un QR es dato ajeno: puede ser un enlace a un sitio trampa o
 * un esquema cualquiera. Por eso lo único que esta herramienta ofrece **abrir**
 * es una página web —`http` o `https`—, y con un clic explícito. Un `file:`, un
 * `javascript:` o un esquema raro no se abren: se muestran y se copian como
 * cualquier otro texto, y qué hacer con ellos lo decide quien mira.
 */

/**
 * El href canónico si el texto es un enlace web, o `null` si no lo es.
 *
 * Devuelve la forma **normalizada** —esquema en minúsculas, sin espacios
 * alrededor— y no el texto crudo a propósito: es lo que hay que pasarle a
 * `open`. El scope del plugin-shell valida con una regex anclada y sensible a
 * mayúsculas, así que `"  https://… \n"` o `"HTTPS://…"` —que un QR bien puede
 * traer— la haría fallar en silencio. El parser WHATWG ya deja esos casos como
 * `https://…`, que sí pasa.
 */
export function enlaceNormalizado(texto: string): string | null {
	let url: URL;
	try {
		url = new URL(texto.trim());
	} catch {
		return null;
	}
	return url.protocol === 'http:' || url.protocol === 'https:' ? url.href : null;
}

/** Si el texto es un enlace web que tiene sentido ofrecer abrir. */
export function esEnlace(texto: string): boolean {
	return enlaceNormalizado(texto) !== null;
}
