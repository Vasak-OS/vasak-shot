/**
 * De una red WiFi leída de un QR a la configuración que pide el plugin de red.
 *
 * El parseo del QR vive en `qr.ts`; acá sólo se traduce el resultado al formato
 * que `connectToWifi` espera. Se separa de `App.vue` para poder probar el mapeo
 * sin montar la ventana: que una red abierta no mande clave, que una oculta
 * lleve el flag, y que el tipo de seguridad caiga en el `enum` correcto.
 */
import { type ConnectToWifiInput, WiFiSecurityType } from '@vasakgroup/plugin-network-manager';
import type { RedWifi, SeguridadWifi } from '@/tools/qr';

/**
 * Del tipo de seguridad que entendemos al `enum` del plugin de red. Los valores
 * de cadena coinciden, pero el `enum` es el tipo que `connectToWifi` pide.
 */
const SEGURIDAD_A_PLUGIN: Record<SeguridadWifi, WiFiSecurityType> = {
	none: WiFiSecurityType.NONE,
	wep: WiFiSecurityType.WEP,
	'wpa-psk': WiFiSecurityType.WPA_PSK,
	'wpa3-psk': WiFiSecurityType.WPA3_PSK,
};

/**
 * La configuración tipada para conectar a la red que trajo el QR.
 *
 * El SSID y la clave son dato ajeno: van como valores tipados, nunca por una
 * shell. Una red abierta (`clave === null`) no manda clave. Una red oculta
 * lleva `hidden: true` para que el plugin marque `802-11-wireless.hidden`;
 * sin eso NetworkManager no sondea un SSID que no se difunde y nunca la
 * encuentra.
 */
export function configDeConexion(red: RedWifi): ConnectToWifiInput {
	return {
		ssid: red.ssid,
		password: red.clave ?? undefined,
		securityType: SEGURIDAD_A_PLUGIN[red.seguridad],
		hidden: red.oculta,
	};
}
