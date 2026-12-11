import { describe, expect, test } from 'bun:test';
import { esEnlace } from '@/tools/qr';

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
