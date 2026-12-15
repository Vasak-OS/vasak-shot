import { describe, expect, test } from 'bun:test';
import { enlaceNormalizado, esEnlace, esWifi, pareceWifi, parsearWifi } from '@/tools/qr';

describe('esEnlace', () => {
	test('ofrece abrir un enlace http o https', () => {
		expect(esEnlace('https://vasak.net.ar/')).toBe(true);
		expect(esEnlace('http://vasak.net.ar/')).toBe(true);
	});

	test('tolera espacios alrededor del enlace', () => {
		expect(esEnlace('  https://vasak.net.ar/ \n')).toBe(true);
	});

	test('no ofrece abrir esquemas que no son web', () => {
		expect(esEnlace('javascript:alert(1)')).toBe(false);
		expect(esEnlace('file:///etc/passwd')).toBe(false);
		expect(esEnlace('ftp://vasak.net.ar/archivo')).toBe(false);
	});

	test('no trata el texto plano ni la cadena vacía como enlace', () => {
		expect(esEnlace('hola mundo')).toBe(false);
		expect(esEnlace('vasak.net.ar')).toBe(false);
		expect(esEnlace('')).toBe(false);
	});
});

describe('enlaceNormalizado', () => {
	test('deja igual un enlace que ya está en su forma canónica', () => {
		expect(enlaceNormalizado('https://vasak.net.ar/')).toBe('https://vasak.net.ar/');
	});

	test('pasa el esquema a minúsculas y agrega la barra final', () => {
		expect(enlaceNormalizado('HTTPS://vasak.net.ar')).toBe('https://vasak.net.ar/');
	});

	test('quita los espacios y saltos de línea alrededor', () => {
		expect(enlaceNormalizado('  https://vasak.net.ar/ \n')).toBe('https://vasak.net.ar/');
	});

	test('devuelve null para lo que no es un enlace web', () => {
		for (const texto of [
			'javascript:alert(1)',
			'file:///etc/passwd',
			'ftp://x',
			'hola mundo',
			'',
		]) {
			expect(enlaceNormalizado(texto)).toBeNull();
		}
	});
});

describe('parsearWifi', () => {
	test('lee una red WPA con clave', () => {
		expect(parsearWifi('WIFI:S:MiRed;T:WPA;P:secreto123;H:false;;')).toEqual({
			ssid: 'MiRed',
			clave: 'secreto123',
			seguridad: 'wpa-psk',
			oculta: false,
		});
	});

	test('una red nopass es abierta y su clave es null', () => {
		expect(parsearWifi('WIFI:S:Cafe;T:nopass;;')).toEqual({
			ssid: 'Cafe',
			clave: null,
			seguridad: 'none',
			oculta: false,
		});
	});

	test('una red abierta descarta la clave aunque el QR traiga un P', () => {
		const red = parsearWifi('WIFI:S:x;T:nopass;P:algo;;');
		expect(red?.seguridad).toBe('none');
		expect(red?.clave).toBeNull();
	});

	test('sin T la red es abierta y la clave es null, nunca cadena vacía', () => {
		const red = parsearWifi('WIFI:S:x;P:;;');
		expect(red?.seguridad).toBe('none');
		expect(red?.clave).toBeNull();
	});

	test('acepta los campos en cualquier orden', () => {
		expect(parsearWifi('WIFI:T:WPA;H:true;P:clave;S:Orden;;')).toEqual({
			ssid: 'Orden',
			clave: 'clave',
			seguridad: 'wpa-psk',
			oculta: true,
		});
	});

	test('H es opcional: ausente, true, 1 y false', () => {
		expect(parsearWifi('WIFI:S:a;T:WPA;P:b;;')?.oculta).toBe(false);
		expect(parsearWifi('WIFI:S:a;T:WPA;P:b;H:true;;')?.oculta).toBe(true);
		expect(parsearWifi('WIFI:S:a;T:WPA;P:b;H:1;;')?.oculta).toBe(true);
		expect(parsearWifi('WIFI:S:a;T:WPA;P:b;H:false;;')?.oculta).toBe(false);
		expect(parsearWifi('WIFI:S:a;T:WPA;P:b;H:quizas;;')?.oculta).toBe(false);
	});

	test('deshace los escapes de ; : y \\ en el SSID', () => {
		expect(parsearWifi(String.raw`WIFI:S:a\;b\:c\\d;T:WPA;P:x;;`)?.ssid).toBe(String.raw`a;b:c\d`);
	});

	test('deshace los escapes de ; : y \\ en la clave', () => {
		expect(parsearWifi(String.raw`WIFI:S:red;T:WPA;P:p\;q\:r\\s;;`)?.clave).toBe(String.raw`p;q:r\s`);
	});

	test('deshace los escapes de coma y comilla', () => {
		const red = parsearWifi('WIFI:S:a\\,b;T:WPA;P:c\\"d;;');
		expect(red?.ssid).toBe('a,b');
		expect(red?.clave).toBe('c"d');
	});

	test('quita las comillas de envoltura del SSID', () => {
		expect(parsearWifi('WIFI:S:"abcd1234";T:WPA;P:x;;')?.ssid).toBe('abcd1234');
	});

	test('quita las comillas de envoltura de la clave', () => {
		expect(parsearWifi('WIFI:S:r;T:WPA;P:"deadbeef";;')?.clave).toBe('deadbeef');
	});

	test('una comilla final escapada no cuenta como envoltura', () => {
		expect(parsearWifi('WIFI:S:"ab\\";T:WPA;P:x;;')?.ssid).toBe('"ab"');
	});

	test('una barra literal antes de la comilla final no la escapa: cierra la envoltura del SSID', () => {
		expect(parsearWifi(String.raw`WIFI:S:"office\\";T:WPA;P:x;;`)?.ssid).toBe('office\\');
	});

	test('la paridad de barras también aplica a la clave entre comillas', () => {
		expect(parsearWifi(String.raw`WIFI:S:x;T:WPA;P:"pass\\";;`)?.clave).toBe('pass\\');
	});

	test('con tres barras antes de la comilla final (impar) la comilla queda escapada', () => {
		expect(parsearWifi(String.raw`WIFI:S:"ab\\\";T:WPA;P:x;;`)?.ssid).toBe('"ab\\"');
	});

	test('mapea el tipo de seguridad', () => {
		const t = (tipo: string, p = 'k') => parsearWifi(`WIFI:S:r;T:${tipo};P:${p};;`)?.seguridad;
		expect(t('wep')).toBe('wep');
		expect(t('WPA')).toBe('wpa-psk');
		expect(t('wpa2')).toBe('wpa-psk');
		expect(t('sae')).toBe('wpa3-psk');
		expect(t('WPA3')).toBe('wpa3-psk');
		expect(t('WEP')).toBe('wep');
	});

	test('un tipo desconocido es protegido si hay clave y abierto si no', () => {
		expect(parsearWifi('WIFI:S:r;T:raro;P:k;;')?.seguridad).toBe('wpa-psk');
		const sinClave = parsearWifi('WIFI:S:r;T:raro;;');
		expect(sinClave?.seguridad).toBe('none');
		expect(sinClave?.clave).toBeNull();
	});

	test('el prefijo es insensible a mayúsculas', () => {
		expect(parsearWifi('wifi:S:r;T:WPA;P:k;;')?.ssid).toBe('r');
		expect(parsearWifi('WiFi:S:r;T:WPA;P:k;;')?.ssid).toBe('r');
	});

	test('con campos duplicados gana el primero', () => {
		const red = parsearWifi('WIFI:S:primera;S:segunda;T:WPA;P:uno;P:dos;;');
		expect(red?.ssid).toBe('primera');
		expect(red?.clave).toBe('uno');
	});

	test('sin S devuelve null', () => {
		expect(parsearWifi('WIFI:T:WPA;P:k;;')).toBeNull();
		expect(parsearWifi('WIFI:')).toBeNull();
	});

	test('con SSID vacío devuelve null', () => {
		expect(parsearWifi('WIFI:S:;;')).toBeNull();
	});

	test('tolera la falta del ; final', () => {
		expect(parsearWifi('WIFI:S:r;T:WPA;P:k')).toEqual({
			ssid: 'r',
			clave: 'k',
			seguridad: 'wpa-psk',
			oculta: false,
		});
	});

	test('una barra invertida colgante al final no rompe y queda literal', () => {
		expect(() => parsearWifi('WIFI:S:ab\\')).not.toThrow();
		expect(parsearWifi('WIFI:S:ab\\')?.ssid).toBe('ab\\');
	});

	test('devuelve null para lo que no es un WIFI:', () => {
		expect(parsearWifi('hola mundo')).toBeNull();
		expect(parsearWifi('https://vasak.net.ar/')).toBeNull();
		expect(parsearWifi('')).toBeNull();
	});

	test('no lanza con entradas malformadas', () => {
		for (const x of [
			'WIFI:;;;;',
			'WIFI:S',
			'WIFI:S:',
			'WIFI:::::',
			'WIFI:S:a;;;;;;;;T',
			'WIFI:\\',
			'WIFI:S:"',
			'WIFI:S:"";;',
			'WIFI:S:a;T:WPA;P:b;H;;',
			'WIFI:S:a;S;;',
		]) {
			expect(() => parsearWifi(x)).not.toThrow();
		}
	});

	test('termina sin lanzar con un valor gigantesco', () => {
		const grande = 'a'.repeat(100_000);
		expect(() => parsearWifi(`WIFI:S:${grande};T:WPA;P:${grande};;`)).not.toThrow();
		expect(parsearWifi(`WIFI:S:${grande};T:WPA;P:k;;`)?.ssid).toHaveLength(100_000);
		expect(() => parsearWifi(`WIFI:${'\\'.repeat(100_001)}`)).not.toThrow();
		expect(() => parsearWifi(`WIFI:${';'.repeat(100_000)}`)).not.toThrow();
	});
});

describe('esWifi', () => {
	test('es verdadero para un WIFI: válido', () => {
		expect(esWifi('WIFI:S:r;T:WPA;P:k;;')).toBe(true);
	});

	test('es falso para texto plano, enlaces y cadena vacía', () => {
		expect(esWifi('hola mundo')).toBe(false);
		expect(esWifi('https://vasak.net.ar/')).toBe(false);
		expect(esWifi('')).toBe(false);
	});

	test('es falso para un WIFI: sin SSID', () => {
		expect(esWifi('WIFI:S:;;')).toBe(false);
	});
});

describe('pareceWifi', () => {
	test('es verdadero para un WIFI: válido', () => {
		expect(pareceWifi('WIFI:S:MiRed;T:WPA;P:clave;;')).toBe(true);
	});

	test('ignora mayúsculas y espacios al inicio', () => {
		expect(pareceWifi('wifi:S:x;;')).toBe(true);
		expect(pareceWifi('  WiFi:S:x;;')).toBe(true);
	});

	test('un WIFI: con SSID vacío parece red pero no se puede parsear, para no mostrar su clave en claro', () => {
		const texto = 'WIFI:S:;T:WPA;P:example-password;;';
		expect(pareceWifi(texto)).toBe(true);
		expect(parsearWifi(texto)).toBeNull();
	});

	test('es falso para enlaces, texto plano y cadena vacía', () => {
		expect(pareceWifi('https://vasak.net.ar/')).toBe(false);
		expect(pareceWifi('hola')).toBe(false);
		expect(pareceWifi('')).toBe(false);
	});
});
