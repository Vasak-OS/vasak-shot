import { describe, expect, test } from 'bun:test';
import { enlaceNormalizado, esEnlace } from '@/tools/qr';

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
