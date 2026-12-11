<script setup lang="ts">
/**
 * Lo que leyó el escáner de QR, para que la persona decida.
 *
 * Un QR puede llevar un enlace a un sitio trampa o cualquier otra carga: por eso
 * esto **sólo muestra el texto**. Copiar es inofensivo; abrir es un clic
 * explícito y únicamente cuando el contenido es una página web —ver
 * `tools/qr`—, con el enlace a la vista y un aviso de que puede engañar. Nada se
 * abre solo.
 *
 * Varios códigos en la misma zona se listan todos: resaltar un QR entre varios
 * en pantalla es justamente para lo que sirve leer una región.
 */
import { useI18n } from '@vasakgroup/tauri-plugin-i18n';
import { computed } from 'vue';
import { esEnlace } from '@/tools/qr';

const { t } = useI18n();

const props = defineProps<{ textos: string[] }>();
const emitir = defineEmits<{ cerrar: []; copiar: [texto: string]; abrir: [enlace: string] }>();

/** Si alguno es un enlace, el aviso de cuidado tiene sentido. */
const hayEnlace = computed(() => props.textos.some(esEnlace));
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
				v-for="(texto, i) in props.textos"
				:key="i"
				class="rounded-corner border border-ui-border bg-ui-bg/60 p-2"
			>
				<!-- El texto tal cual, seleccionable y cortado por donde sea: una
				     URL larga no puede empujar el panel fuera de la pantalla. -->
				<p class="select-text break-all font-mono text-tx-main text-xs">{{ texto }}</p>
				<div class="mt-2 flex items-center justify-end gap-1.5">
					<button
						type="button"
						class="rounded-corner px-2.5 py-1 text-sm text-tx-main hover:bg-ui-surface"
						@click="emitir('copiar', texto)"
					>
						{{ t('shot.copiar') }}
					</button>
					<!-- Abrir sólo si es una página web, y nunca solo: es la única
					     acción que sale de esta máquina. -->
					<button
						v-if="esEnlace(texto)"
						type="button"
						class="rounded-corner bg-primary px-2.5 py-1 font-medium text-sm text-tx-on-primary hover:brightness-110"
						@click="emitir('abrir', texto)"
					>
						{{ t('shot.qrAbrir') }}
					</button>
				</div>
			</li>
		</ul>

		<p v-if="hayEnlace" class="mt-2.5 text-tx-muted text-xs">{{ t('shot.qrAviso') }}</p>
	</section>
</template>
