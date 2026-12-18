import { describe, expect, test } from 'bun:test';
import { WiFiSecurityType } from '@vasakgroup/plugin-network-manager';
import { type RedWifi, parsearWifi } from '@/tools/qr';
import { configDeConexion } from '@/tools/wifi';

const redBase: RedWifi = { ssid: 'Casa', clave: 'secreta123', seguridad: 'wpa-psk', oculta: false };

describe('configDeConexion', () => {
	test('una red oculta pide conectar con el flag hidden activo', () => {
		const config = configDeConexion({ ...redBase, oculta: true });
		expect(config.hidden).toBe(true);
	});

	test('una red visible no pide conexión oculta', () => {
		const config = configDeConexion({ ...redBase, oculta: false });
		expect(config.hidden).toBe(false);
	});

	test('una red abierta no manda clave y usa seguridad ninguna', () => {
		const config = configDeConexion({ ssid: 'Cafe', clave: null, seguridad: 'none', oculta: false });
		expect(config.password).toBeUndefined();
		expect(config.securityType).toBe(WiFiSecurityType.NONE);
	});

	test('una red con clave la pasa tal cual junto con el SSID', () => {
		const config = configDeConexion(redBase);
		expect(config.ssid).toBe('Casa');
		expect(config.password).toBe('secreta123');
	});

	test('cada tipo de seguridad cae en el valor correcto del plugin', () => {
		const casos: [RedWifi['seguridad'], WiFiSecurityType][] = [
			['none', WiFiSecurityType.NONE],
			['wep', WiFiSecurityType.WEP],
			['wpa-psk', WiFiSecurityType.WPA_PSK],
			['wpa3-psk', WiFiSecurityType.WPA3_PSK],
		];
		for (const [seguridad, esperado] of casos) {
			expect(configDeConexion({ ...redBase, seguridad }).securityType).toBe(esperado);
		}
	});
});

describe('del QR a la conexión', () => {
	test('un QR con H:true termina pidiendo conectar a una red oculta', () => {
		const red = parsearWifi('WIFI:S:Escondida;T:WPA;P:clave1234;H:true;;');
		expect(red).not.toBeNull();
		const config = configDeConexion(red as RedWifi);
		expect(config.hidden).toBe(true);
		expect(config.ssid).toBe('Escondida');
		expect(config.password).toBe('clave1234');
	});

	test('un QR con H:false o sin H pide una conexión normal', () => {
		const qrs = ['WIFI:S:Visible;T:WPA;P:clave1234;H:false;;', 'WIFI:S:Visible;T:WPA;P:clave1234;;'];
		for (const qr of qrs) {
			const red = parsearWifi(qr);
			expect(red).not.toBeNull();
			expect(configDeConexion(red as RedWifi).hidden).toBe(false);
		}
	});
});
