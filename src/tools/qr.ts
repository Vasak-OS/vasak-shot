/**
 * Qué se puede hacer con el texto de un QR, del lado seguro.
 *
 * El contenido de un QR es dato ajeno: puede ser un enlace a un sitio trampa o
 * un esquema cualquiera. Por eso lo único que esta herramienta ofrece **abrir**
 * es una página web —`http` o `https`—, y con un clic explícito. Un `file:`, un
 * `javascript:` o un esquema raro no se abren: se muestran y se copian como
 * cualquier otro texto, y qué hacer con ellos lo decide quien mira.
 */

/** Si el texto es un enlace web que tiene sentido ofrecer abrir. */
export function esEnlace(texto: string): boolean {
	let url: URL;
	try {
		url = new URL(texto.trim());
	} catch {
		return false;
	}
	return url.protocol === 'http:' || url.protocol === 'https:';
}
