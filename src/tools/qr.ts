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

/**
 * Tipo de seguridad de una red, en los mismos valores que entiende el plugin de
 * red (`WiFiSecurityType`). Mantenerlos iguales es a propósito: el que sale de
 * acá se le pasa tal cual a `connectToWifi`, sin una tabla de traducción que se
 * pueda desincronizar.
 */
export type SeguridadWifi = 'none' | 'wep' | 'wpa-psk' | 'wpa3-psk';

/**
 * Una red WiFi leída de un QR, ya en forma usable.
 *
 * `clave` es `null` en una red abierta —nunca una cadena vacía—: una red sin
 * contraseña no lleva ninguna, y confundir «vacía» con «abierta» haría que
 * NetworkManager intente autenticar con una clave de cero caracteres.
 */
export interface RedWifi {
	ssid: string;
	clave: string | null;
	seguridad: SeguridadWifi;
	oculta: boolean;
}

/**
 * Deshace los escapes `\\`, `\;`, `\,`, `\:` y `\"` de un valor del formato
 * `WIFI:`: la barra invertida protege al siguiente carácter, que entra literal.
 *
 * Una barra suelta al final —sin nada que proteger— se deja como barra: no hay
 * carácter siguiente que consumir, y salirse del arreglo sería justo la clase de
 * cosa que una entrada malformada no tiene que provocar.
 */
function desescapar(valor: string): string {
	let salida = '';
	for (let i = 0; i < valor.length; i++) {
		if (valor[i] === '\\' && i + 1 < valor.length) {
			salida += valor[i + 1];
			i++;
		} else {
			salida += valor[i];
		}
	}
	return salida;
}

/**
 * Parte el cuerpo del `WIFI:` en campos por cada `;` **sin escapar**.
 *
 * Recorre carácter por carácter —nada de expresiones regulares, que con una
 * entrada armada para eso pueden dispararse— y respeta los escapes: un `\;` es
 * parte del valor, no un separador. Los campos quedan con sus escapes intactos;
 * se deshacen recién en el valor, después de separar la clave.
 */
function partirCampos(cuerpo: string): string[] {
	const campos: string[] = [];
	let actual = '';
	for (let i = 0; i < cuerpo.length; i++) {
		const c = cuerpo[i];
		if (c === '\\' && i + 1 < cuerpo.length) {
			actual += c + cuerpo[i + 1];
			i++;
		} else if (c === ';') {
			campos.push(actual);
			actual = '';
		} else {
			actual += c;
		}
	}
	if (actual.length > 0) campos.push(actual);
	return campos;
}

/**
 * Separa un campo en `[clave, valor]` por el **primer `:` sin escapar**, o
 * `null` si no hay ninguno.
 *
 * El `:` que separa la clave del valor es el primero que no esté escapado: un
 * `\:` dentro del valor —una clave que lo contenga, por caso— no cuenta.
 */
function partirClaveValor(campo: string): [string, string] | null {
	for (let i = 0; i < campo.length; i++) {
		if (campo[i] === '\\') {
			i++;
			continue;
		}
		if (campo[i] === ':') {
			return [campo.slice(0, i), campo.slice(i + 1)];
		}
	}
	return null;
}

/**
 * Si la comilla final de un valor está escapada, según la **paridad** de las
 * barras invertidas que la preceden.
 *
 * `\"` escapa la comilla, pero `\\"` es una barra literal seguida de una comilla
 * que **sí** cierra, y `\\\"` es barra literal más comilla escapada. Lo decide
 * cuántas barras seguidas hay justo antes de la comilla: un número **impar** la
 * escapa; **par** —cero incluido— la deja cerrando de verdad. Mirar sólo los dos
 * últimos caracteres (`\"`) se equivoca con `\\"`, que es el caso de un SSID
 * terminado en barra.
 */
function comillaFinalEscapada(valor: string): boolean {
	let barras = 0;
	for (let i = valor.length - 2; i >= 0 && valor[i] === '\\'; i--) barras++;
	return barras % 2 === 1;
}

/**
 * El valor de un campo, sin las comillas de envoltura y con los escapes
 * deshechos.
 *
 * Algunos generadores encierran el SSID entre comillas —para dejar claro que un
 * valor que parece hexadecimal es texto literal—, así que un par de comillas que
 * envuelve todo el valor se quita. Una comilla final **escapada** no cierra
 * nada, así que no se la trata como envoltura; la paridad de las barras de
 * antes es la que dice si lo está (ver `comillaFinalEscapada`).
 */
function valorDesescapado(bruto: string): string {
	let valor = bruto;
	if (
		valor.length >= 2 &&
		valor.startsWith('"') &&
		valor.endsWith('"') &&
		!comillaFinalEscapada(valor)
	) {
		valor = valor.slice(1, -1);
	}
	return desescapar(valor);
}

/**
 * El tipo de seguridad a partir del campo `T`, o `none` si no hay con qué
 * decidirlo.
 *
 * `nopass`, vacío o ausente es una red abierta. `WPA` y `WPA2` comparten el
 * `wpa-psk` de NetworkManager; `SAE`/`WPA3`, el `sae`. Un valor desconocido se
 * toma como protegido sólo si vino una clave —si no, tratarlo como protegido
 * dejaría una red abierta pidiendo contraseña—.
 */
function seguridadDe(tipo: string | undefined, hayClave: boolean): SeguridadWifi {
	switch ((tipo ?? '').trim().toLowerCase()) {
		case '':
		case 'nopass':
			return 'none';
		case 'wep':
			return 'wep';
		case 'sae':
		case 'wpa3':
			return 'wpa3-psk';
		case 'wpa':
		case 'wpa2':
		case 'wpa-psk':
		case 'wpa2-psk':
			return 'wpa-psk';
		default:
			return hayClave ? 'wpa-psk' : 'none';
	}
}

/**
 * La red WiFi que describe el texto de un QR, o `null` si no es un `WIFI:`.
 *
 * El formato es `WIFI:S:<ssid>;T:<WPA|WEP|nopass>;P:<clave>;H:<true|false>;;`,
 * con los campos en cualquier orden, `H` opcional y escapes dentro de los
 * valores. El contenido de un QR es dato ajeno, así que esto **sólo describe**:
 * conectar es una decisión aparte, con un clic explícito. El parser es lineal y
 * **no lanza** con ninguna entrada —escapes rotos, campos de más, valores
 * enormes—: lo peor que hace es devolver `null`.
 *
 * Ante campos repetidos gana el primero: una red con dos `P:` no deja que el
 * segundo pise la clave que se mostró. Sin `S`, o con un SSID vacío, no hay a
 * qué conectarse y devuelve `null`.
 */
export function parsearWifi(texto: string): RedWifi | null {
	const limpio = texto.trimStart();
	if (!/^wifi:/i.test(limpio)) return null;

	const campos = partirCampos(limpio.slice(5));
	const valores = new Map<string, string>();
	for (const campo of campos) {
		const par = partirClaveValor(campo);
		if (!par) continue;
		const clave = desescapar(par[0]).trim().toUpperCase();
		// El primero gana: un segundo campo con la misma clave se ignora.
		if (!valores.has(clave)) valores.set(clave, par[1]);
	}

	const ssidBruto = valores.get('S');
	if (ssidBruto === undefined) return null;
	const ssid = valorDesescapado(ssidBruto);
	if (ssid === '') return null;

	const claveBruta = valores.get('P');
	let clave = claveBruta === undefined ? null : valorDesescapado(claveBruta);
	if (clave === '') clave = null;

	const tipoBruto = valores.get('T');
	const seguridad = seguridadDe(
		tipoBruto === undefined ? undefined : desescapar(tipoBruto),
		clave !== null
	);
	// Una red abierta no lleva clave, aunque el QR traiga un `P`: pasársela a
	// NetworkManager la haría intentar autenticar donde no hay con qué.
	if (seguridad === 'none') clave = null;

	const oculta = ['true', '1'].includes(
		(valores.get('H') === undefined ? '' : desescapar(valores.get('H') as string))
			.trim()
			.toLowerCase()
	);

	return { ssid, clave, seguridad, oculta };
}

/** Si el texto de un QR describe una red WiFi a la que ofrecer conectarse. */
export function esWifi(texto: string): boolean {
	return parsearWifi(texto) !== null;
}

/**
 * Si el texto **arranca** con el prefijo `WIFI:`, parsee o no.
 *
 * Es distinto de `esWifi`: un `WIFI:` roto o con el SSID vacío parece una red
 * pero no describe ninguna. La diferencia importa para no mostrar como texto
 * crudo un `WIFI:` que no parseó —ese texto lleva la clave en claro—: se sabe
 * que **era** una red aunque no se la pueda usar.
 */
export function pareceWifi(texto: string): boolean {
	return /^\s*wifi:/i.test(texto);
}
