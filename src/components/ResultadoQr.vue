<script setup lang="ts">
/**
 * Lo que leyó el escáner de QR, para que la persona decida.
 *
 * Un QR puede llevar un enlace a un sitio trampa o cualquier otra carga: por eso
 * esto **sólo muestra**. Copiar es inofensivo; abrir —cuando es una página web—
 * y conectarse —cuando es una red WiFi— son clics explícitos, con el dato a la
 * vista y un aviso de que puede engañar. Nada se abre ni se conecta solo.
 *
 * Una red WiFi no se muestra como su texto crudo: ese texto lleva la clave en
 * claro. Se muestra el nombre de la red y su seguridad, legibles, y la clave se
 * queda adentro —se usa sólo si la persona decide conectarse—.
 *
 * Varios códigos en la misma zona se listan todos: resaltar un QR entre varios
 * en pantalla es justamente para lo que sirve leer una región.
 */
import { useI18n } from '@vasakgroup/tauri-plugin-i18n';
import { computed } from 'vue';
import { esEnlace, pareceWifi, parsearWifi, type RedWifi, type SeguridadWifi } from '@/tools/qr';

const { t } = useI18n();

const props = defineProps<{ textos: string[]; conectando?: boolean }>();
const emitir = defineEmits<{
	cerrar: [];
	copiar: [texto: string];
	abrir: [enlace: string];
	conectar: [red: RedWifi];
}>();

/**
 * Cada código leído junto con la red que describe, y si al menos **parecía** una
 * red (empezaba con `WIFI:`).
 *
 * Se parsea una vez acá y no en el template: así el `v-for` se queda con
 * mostrar, y un QR de WiFi se distingue de uno de texto sin volver a analizarlo
 * en cada acción. `pareceWifi` sin `wifi` es un `WIFI:` que no parseó —SSID
 * vacío, campos rotos—: no se muestra su texto crudo, que lleva la clave.
 */
const entradas = computed(() =>
	props.textos.map((texto) => ({ texto, wifi: parsearWifi(texto), pareceWifi: pareceWifi(texto) }))
);

/** Si alguno es un enlace, el aviso de cuidado tiene sentido. */
const hayEnlace = computed(() => props.textos.some(esEnlace));

/** Si alguno es una red, el aviso de conectar con cuidado tiene sentido. */
const hayWifi = computed(() => entradas.value.some((e) => e.wifi !== null));

/** El nombre del protocolo, o «Abierta» para una red sin clave. */
function etiquetaSeguridad(seguridad: SeguridadWifi): string {
	const nombres: Record<SeguridadWifi, string> = {
		none: t('shot.qrWifiAbierta'),
		wep: 'WEP',
		'wpa-psk': 'WPA',
		'wpa3-psk': 'WPA3',
	};
	return nombres[seguridad];
}
</script>

<template>
	<section
		data-sin-arrastre
		class="-translate-x-1/2 absolute bottom-24 left-1/2 w-[30rem] max-w-[calc(100vw-2rem)] rounded-corner border border-ui-border bg-ui-surface/95 p-4 text-tx-main shadow-lg"
	>
		<div class="mb-2 flex items-center justify-between">
			<h2 class="font-medium text-sm">{{ t('shot.qrTitulo') }}</h2>
			<button
				type="button"
				class="rounded-corner px-2 py-1 text-tx-muted text-xs hover:bg-ui-bg"
				@click="emitir('cerrar')"
			>
				{{ t('shot.cerrar') }}
			</button>
		</div>

		<!-- Sin ningún código: no es un error, es que ahí no había nada que leer.
		     Se dice con todas las letras para no dejar el panel vacío. -->
		<p v-if="props.textos.length === 0" class="text-tx-muted text-xs">
			{{ t('shot.qrNada') }}
		</p>

		<ul v-else class="flex max-h-[18rem] flex-col gap-2 overflow-y-auto">
			<li
				v-for="(entrada, i) in entradas"
				:key="i"
				class="rounded-corner border border-ui-border bg-ui-bg/60 p-2"
			>
				<!-- Una red WiFi: el nombre y la seguridad, legibles. La clave no se
				     muestra —está en el texto crudo, que acá no se enseña— y sólo se
				     usa si la persona decide conectarse. -->
				<template v-if="entrada.wifi">
					<div class="flex items-baseline justify-between gap-2">
						<p class="select-text break-all font-medium text-sm text-tx-main">
							{{ entrada.wifi.ssid }}
						</p>
						<span class="shrink-0 text-tx-muted text-xs">{{ t('shot.qrWifiRed') }}</span>
					</div>
					<p class="mt-0.5 text-tx-muted text-xs">
						{{ etiquetaSeguridad(entrada.wifi.seguridad) }}
						<span v-if="entrada.wifi.oculta"> · {{ t('shot.qrWifiOculta') }}</span>
					</p>
					<!-- Una red oculta no se puede conectar desde acá todavía: el plugin
					     de red no sabe marcarla como oculta, y sin eso NetworkManager no
					     la encuentra. Se dice así —no disponible— en vez de ofrecer un
					     «Conectar» que se quedaría buscando una red que nunca aparece. -->
					<p v-if="entrada.wifi.oculta" class="mt-2 text-tx-muted text-xs">
						{{ t('shot.qrWifiOcultaNoDisponible') }}
					</p>
					<div v-else class="mt-2 flex items-center justify-end">
						<!-- Conectarse nunca pasa solo: es la decisión de la persona,
						     con la red a la vista, igual que abrir un enlace. Se
						     deshabilita mientras hay un pedido en curso para que dos
						     clics no mezclen el resultado de uno con el del otro. -->
						<button
							type="button"
							class="rounded-corner bg-primary px-2.5 py-1 font-medium text-sm text-tx-on-primary hover:brightness-110 disabled:opacity-50"
							:disabled="props.conectando"
							@click="emitir('conectar', entrada.wifi)"
						>
							{{ t('shot.qrConectar') }}
						</button>
					</div>
				</template>

				<!-- Un `WIFI:` que no parseó —SSID vacío, campos rotos—: parecía una
				     red pero no se la puede usar. NO se muestra su texto crudo, que
				     lleva la clave en claro; se dice que el código es ilegible y no se
				     ofrece conectar. -->
				<template v-else-if="entrada.pareceWifi">
					<div class="flex items-baseline justify-between gap-2">
						<p class="text-tx-muted text-sm">{{ t('shot.qrWifiInvalida') }}</p>
						<span class="shrink-0 text-tx-muted text-xs">{{ t('shot.qrWifiRed') }}</span>
					</div>
				</template>

				<!-- Cualquier otro código: el texto tal cual, seleccionable y cortado
				     por donde sea para que una URL larga no empuje el panel fuera de
				     la pantalla. -->
				<template v-else>
					<p class="select-text break-all font-mono text-tx-main text-xs">{{ entrada.texto }}</p>
					<div class="mt-2 flex items-center justify-end gap-1.5">
						<button
							type="button"
							class="rounded-corner px-2.5 py-1 text-sm text-tx-main hover:bg-ui-surface"
							@click="emitir('copiar', entrada.texto)"
						>
							{{ t('shot.copiar') }}
						</button>
						<!-- Abrir sólo si es una página web, y nunca solo: es una de las
						     acciones que salen de esta máquina. -->
						<button
							v-if="esEnlace(entrada.texto)"
							type="button"
							class="rounded-corner bg-primary px-2.5 py-1 font-medium text-sm text-tx-on-primary hover:brightness-110"
							@click="emitir('abrir', entrada.texto)"
						>
							{{ t('shot.qrAbrir') }}
						</button>
					</div>
				</template>
			</li>
		</ul>

		<p v-if="hayEnlace" class="mt-2.5 text-tx-muted text-xs">{{ t('shot.qrAviso') }}</p>
		<p v-if="hayWifi" class="mt-2.5 text-tx-muted text-xs">{{ t('shot.qrWifiAviso') }}</p>
	</section>
</template>
