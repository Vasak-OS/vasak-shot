//! Sacar la captura, y recortarla.
//!
//! # Por qué se captura antes de mostrar nada
//!
//! Crear una ventana de Tauri bajo demanda tarda **entre uno y dos segundos** —lo
//! medimos en las ventanas del escritorio y del selector de acentos—. Una
//! herramienta de capturas que abre ventana y *después* captura pierde justo el
//! momento que se quería guardar: el menú que estaba abierto se cerró, el cursor
//! se movió, la notificación desapareció.
//!
//! Así que el orden es al revés. Primero la captura, que tarda unos 100 ms, y
//! recién entonces la ventana, que muestra ese cuadro **congelado**. La lentitud
//! de la interfaz deja de importar porque el instante ya está guardado, y de paso
//! la selección se hace sobre una imagen quieta en lugar de sobre una pantalla
//! que sigue cambiando debajo.
//!
//! # Por qué los píxeles los tomamos nosotros
//!
//! Durante un tiempo esto llamaba a `grim`, que habla `zwlr_screencopy` bien y
//! viene en la ISO. El motivo para dejar de hacerlo no es técnico sino de
//! permisos: el escritorio limita **por ejecutable** quién puede pedirle al
//! compositor los protocolos que ven la sesión, y con `grim` en esa lista
//! cualquier programa capturaba la pantalla entera llamándolo. Medido: un guion
//! de dos líneas sacó una captura de 290 950 bytes sin estar permitido.
//!
//! Así que la parte difícil está en `pantalla.rs`, y `grim` puede salir de la
//! lista. Se sigue recortando acá y no al capturar: una sola captura en lugar de
//! dos, así lo que se guarda es exactamente el instante que se vio.
//!
//! # Dos espacios de coordenadas, y por qué se confundían
//!
//! `grim` sin argumentos compone **todas** las salidas en una sola imagen, puestas
//! donde el layout las tiene. La ventana del selector, en cambio, es una
//! superficie de `gtk-layer-shell`, y una superficie de layer-shell vive en **una**
//! salida.
//!
//! Así que hay dos espacios: los píxeles de la captura compuesta y los de la
//! ventana. Durante un tiempo se usaron como si fueran el mismo —el `clientX` del
//! ratón entraba directo como coordenada de la imagen— y en una sola pantalla eso
//! funciona por casualidad, porque los dos orígenes coinciden.
//!
//! Con dos pantallas no. Con dos monitores de 1920x1080 apilados en vertical, la
//! composición mide 1920x2160 y la ventana 1920x1080: **todo lo que se elegía en
//! la pantalla de abajo se recortaba de la de arriba**. Y el comentario de acá
//! culpaba a la geometría de `grim` por «no coincidir con las de la pantalla»,
//! cuando lo que no coincidía era esto.
//!
//! `Region::en_la_captura` es la traducción, y es donde vive la única cuenta que
//! importa: sumar el origen de la salida y multiplicar por la escala.

use std::path::{Path, PathBuf};

/// Una captura ya tomada, esperando en disco.
#[derive(Debug, PartialEq, Eq)]
pub struct Captura {
    pub ruta: PathBuf,
    pub ancho: u32,
    pub alto: u32,
    /// Las salidas que entraron en la composición, en coordenadas del layout,
    /// con sus píxeles sin estirar cuando la composición los estiró.
    ///
    /// Van con la captura y no se preguntan de nuevo: son las que había en ese
    /// instante, igual que los píxeles y que las ventanas. Un monitor
    /// desenchufado entre la captura y la elección dejaría `--salida` apuntando
    /// a un rectángulo que la imagen no tiene.
    pub copias: Vec<crate::pantalla::Copia>,
}

/// Una región elegida con el ratón.
///
/// Los campos son `i32` y no `u32` a propósito: arrastrando hacia arriba o hacia
/// la izquierda, el ancho y el alto salen **negativos**, y quien los recibe tiene
/// que poder representarlos antes de normalizarlos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Region {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

impl Captura {
    /// Las salidas que entraron, sin sus píxeles.
    ///
    /// Es lo que cruza al frontend y lo que `--salida` busca por nombre; los
    /// mapas de bits se quedan de este lado.
    pub fn salidas(&self) -> Vec<Monitor> {
        self.copias.iter().map(|c| c.salida.clone()).collect()
    }
}

impl Region {
    /// Deja la región con origen arriba a la izquierda y medidas positivas.
    ///
    /// Arrastrar hacia arriba o hacia la izquierda es tan válido como hacia abajo
    /// y a la derecha, y produce medidas negativas. Sin normalizar, el recorte
    /// recibe un ancho negativo y devuelve una imagen vacía o falla — según la
    /// biblioteca, sin decir por qué.
    pub fn normalizada(self) -> Self {
        let (x, ancho) = if self.ancho < 0 {
            (self.x + self.ancho, -self.ancho)
        } else {
            (self.x, self.ancho)
        };
        let (y, alto) = if self.alto < 0 {
            (self.y + self.alto, -self.alto)
        } else {
            (self.y, self.alto)
        };
        Self { x, y, ancho, alto }
    }

    /// Lleva una selección hecha en la ventana a píxeles de la captura compuesta.
    ///
    /// Es la cuenta que faltaba. La ventana del selector cubre **una** salida y su
    /// origen es la esquina de esa salida; la captura contiene **todas**, puestas
    /// donde el layout las tiene. Sin sumar el origen de la salida, elegir en el
    /// segundo monitor recorta del primero: con dos pantallas apiladas, un clic en
    /// `y = 40` de la de abajo se leía como `y = 40` de la de arriba.
    ///
    /// La escala se aplica después de sumar, no antes: el origen de la salida está
    /// en unidades del layout igual que la selección.
    ///
    /// `salida` tiene que venir **relativa al origen del layout** —ver
    /// `Salida::relativa_a`—, porque es en ese espacio donde `grim` compone.
    ///
    /// El tamaño sale de restar los dos bordes ya transformados, no de escalar el
    /// ancho por su cuenta. Con escala fraccionaria las dos cuentas no dan lo
    /// mismo: con escala 1.25, la selección `[2, 4)` tiene su borde derecho en
    /// `6 - 3 = 3`, mientras que redondear el ancho aparte da `round(2 * 1.25) =
    /// 3`… y para `[2, 3)` daría un píxel de más. El borde manda, porque es lo
    /// que decide qué píxeles entran.
    pub fn en_la_captura(self, salida: Salida, escala: (f64, f64)) -> Self {
        let n = self.normalizada();
        let (ex, ey) = escala;

        let x0 = (f64::from(salida.x + n.x) * ex).round() as i32;
        let y0 = (f64::from(salida.y + n.y) * ey).round() as i32;
        let x1 = (f64::from(salida.x + n.x + n.ancho) * ex).round() as i32;
        let y1 = (f64::from(salida.y + n.y + n.alto) * ey).round() as i32;

        Self {
            x: x0,
            y: y0,
            ancho: x1 - x0,
            alto: y1 - y0,
        }
    }

    /// Recorta la región a lo que de verdad existe en la imagen.
    ///
    /// Se puede arrastrar más allá del borde de la pantalla —el puntero llega, la
    /// imagen no—, y también empezar fuera. Sin este ajuste, el recorte pide
    /// píxeles que no están: `image` paniquea con un `sub_image` fuera de rango.
    ///
    /// Devuelve `None` si no queda nada: una selección enteramente fuera de la
    /// imagen, o de cero píxeles porque fue un clic sin arrastrar.
    pub fn recortada_a(self, ancho_imagen: u32, alto_imagen: u32) -> Option<Self> {
        let n = self.normalizada();

        let x0 = n.x.max(0);
        let y0 = n.y.max(0);
        let x1 = (n.x + n.ancho).min(ancho_imagen as i32);
        let y1 = (n.y + n.alto).min(alto_imagen as i32);

        if x1 <= x0 || y1 <= y0 {
            return None;
        }

        Some(Self {
            x: x0,
            y: y0,
            ancho: x1 - x0,
            alto: y1 - y0,
        })
    }
}

/// Una salida y dónde cae dentro del layout.
///
/// Las coordenadas son las del layout de salidas, que es el mismo espacio en el
/// que `grim` compone: una salida en `y = 1080` aporta sus píxeles a partir de esa
/// altura de la imagen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Salida {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

impl Salida {
    /// La salida que cubre todo el layout, para cuando hay una sola pantalla.
    pub fn entera(ancho: i32, alto: i32) -> Self {
        Self {
            x: 0,
            y: 0,
            ancho,
            alto,
        }
    }

    /// Esta salida con el origen del layout restado.
    ///
    /// Hace falta porque **el origen del layout no siempre es (0, 0)**. Un
    /// monitor puesto a la izquierda o arriba del primario tiene coordenadas
    /// negativas, y `grim` compone desde la esquina del rectángulo que abarca
    /// todo: su píxel (0, 0) es el origen mínimo, no el cero del layout. Sin
    /// restarlo, una salida en `x = -1920` pediría un recorte en `x` negativo.
    pub fn relativa_a(self, layout: Salida) -> Self {
        Self {
            x: self.x - layout.x,
            y: self.y - layout.y,
            ..self
        }
    }
}

/// Una salida con el nombre con el que el compositor la nombra.
///
/// El nombre es el del conector —`HDMI-A-1`, `eDP-1`—, el mismo que muestran
/// `wlr-randr` y los ajustes de pantalla. Inventar otro vocabulario para
/// `--salida` obligaría a traducirlo a mano cada vez que alguien quiere saber
/// cómo se llama su monitor.
///
/// Plana y no `{ nombre, area }` porque cruza al frontend igual que `Ventana`,
/// y ahí un rectángulo anidado hay que desarmarlo en cada uso.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Monitor {
    pub nombre: String,
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

impl Monitor {
    /// Un monitor a partir de su nombre y su rectángulo.
    pub fn nuevo(nombre: impl Into<String>, area: Salida) -> Self {
        Self {
            nombre: nombre.into(),
            x: area.x,
            y: area.y,
            ancho: area.ancho,
            alto: area.alto,
        }
    }

    /// El rectángulo que ocupa en el layout.
    pub fn area(&self) -> Salida {
        Salida {
            x: self.x,
            y: self.y,
            ancho: self.ancho,
            alto: self.alto,
        }
    }

    /// Este monitor con el origen de `origen` restado.
    ///
    /// Es lo que lo lleva a coordenadas del selector, que es el espacio en el
    /// que el frontend manda las regiones: la salida que el selector tapa queda
    /// en (0, 0) y las demás alrededor, con las coordenadas que les toquen —
    /// negativas las que estén arriba o a la izquierda. Ver `Region::en_la_captura`,
    /// que deshace exactamente esta resta.
    pub fn relativo_a(&self, origen: Salida) -> Self {
        Self {
            nombre: self.nombre.clone(),
            x: self.x - origen.x,
            y: self.y - origen.y,
            ..*self
        }
    }

    /// Esta salida entera, en píxeles de la captura compuesta.
    ///
    /// Pasa por `Region::en_la_captura` y no hace la cuenta de nuevo: es la
    /// única traducción que hay, y tener una segunda que multiplica y suma por
    /// su cuenta es tener dos que se separan.
    pub fn en_la_captura(&self, layout: Salida, escala: (f64, f64)) -> Region {
        Region {
            x: 0,
            y: 0,
            ancho: self.ancho,
            alto: self.alto,
        }
        .en_la_captura(self.area().relativa_a(layout), escala)
    }
}

/// El rectángulo que abarcan todas estas salidas, con su origen.
///
/// El mismo encuadre que `grim` compone y que `lib.rs` calcula por GDK, pero a
/// partir de lo que informó el propio protocolo de captura. Hace falta porque
/// el camino de `--salida` no abre ninguna ventana: no hay display de GTK al
/// que preguntarle.
pub fn layout_de(salidas: &[Monitor]) -> Salida {
    let Some(primera) = salidas.first() else {
        // Sin salidas no hay rectángulo, y un cero es más honesto que un
        // centinela: `escala_de` lo lee como «no sé» y contesta escala uno.
        return Salida {
            x: 0,
            y: 0,
            ancho: 0,
            alto: 0,
        };
    };

    // Sumas y restas saturantes: los números los informa el compositor, y una
    // geometría absurda —un tamaño cerca de `i32::MAX`— desbordaría. En
    // depuración eso es un pánico, o sea la captura perdida por un dato que no
    // controlamos; saturando queda un rectángulo sin sentido pero finito, que es
    // lo que `escala_de` ya sabe tratar.
    let mut min_x = primera.x;
    let mut min_y = primera.y;
    let mut max_x = primera.x.saturating_add(primera.ancho);
    let mut max_y = primera.y.saturating_add(primera.alto);

    for s in &salidas[1..] {
        min_x = min_x.min(s.x);
        min_y = min_y.min(s.y);
        max_x = max_x.max(s.x.saturating_add(s.ancho));
        max_y = max_y.max(s.y.saturating_add(s.alto));
    }

    Salida {
        x: min_x,
        y: min_y,
        ancho: max_x.saturating_sub(min_x),
        alto: max_y.saturating_sub(min_y),
    }
}

/// La salida que se llama así, o un error que dice cuáles hay.
///
/// El error lleva la lista entera a propósito: quien escribió mal el nombre no
/// tiene de dónde sacarlo —los conectores no se muestran en ningún lado del
/// escritorio— y un «no existe» a secas obliga a ir a buscarlo con otra
/// herramienta.
///
/// Sin distinguir mayúsculas: el compositor dice `HDMI-A-1` y quien lo teclea
/// escribe `hdmi-a-1`. Que eso falle no protege de nada.
pub fn buscar<'a>(salidas: &'a [Monitor], nombre: &str) -> Result<&'a Monitor, String> {
    salidas
        .iter()
        .find(|s| s.nombre.eq_ignore_ascii_case(nombre))
        .ok_or_else(|| {
            let nombres: Vec<&str> = salidas.iter().map(|s| s.nombre.as_str()).collect();
            if nombres.is_empty() {
                format!(
                    "no hay ninguna pantalla que se llame «{nombre}», y no se pudo copiar ninguna"
                )
            } else {
                format!(
                    "no hay ninguna pantalla que se llame «{nombre}»; las que hay son: {}",
                    nombres.join(", ")
                )
            }
        })
}

/// La salida que ocupa exactamente ese rectángulo.
///
/// Por geometría y no por el nombre que dé GTK: `GdkMonitor::model()` devuelve
/// el modelo del monitor en algunos backends y el conector en otros, así que
/// comparar contra el nombre de `xdg_output` cruzaría dos vocabularios. La
/// posición y el tamaño lógicos, en cambio, son el mismo número en los dos
/// lados.
pub fn nombre_de(salidas: &[Monitor], area: Salida) -> Option<&str> {
    salidas
        .iter()
        .find(|s| s.area() == area)
        .map(|s| s.nombre.as_str())
}

/// Cuántos píxeles de la captura hay por cada unidad del layout.
///
/// Normalmente uno: el layout está en píxeles lógicos y `grim` compone a esa
/// escala. En una pantalla HiDPI con escala 2, la imagen sale al doble y esta
/// razón lo absorbe sin que nadie más tenga que saberlo.
///
/// Se calcula de los números reales —el tamaño de la imagen contra el del
/// layout— en lugar de leer el factor de escala de cada salida, porque lo que
/// importa es la relación que de verdad quedó, no la que debería haber quedado.
///
/// **Con salidas de escalas distintas esta razón sigue siendo exacta**, y vale
/// decir por qué porque acá decía lo contrario: `componer` lleva *todas* las
/// pantallas a la escala mayor, así que la imagen mide exactamente el layout por
/// esta razón y la traducción de una selección cae donde tiene que caer, esté en
/// la pantalla que esté. Hay una prueba que lo fija.
///
/// Lo que sí cambia con escalas distintas es de dónde conviene sacar los
/// píxeles: la de menor escala entra **estirada** en el lienzo, y recortar de
/// ahí da una imagen más grande y borrosa que la que se eligió. Para eso está
/// `pantalla::Copia`, que guarda los de verdad.
pub fn escala_de(imagen: (u32, u32), layout: Salida) -> (f64, f64) {
    let ex = if layout.ancho > 0 {
        f64::from(imagen.0) / f64::from(layout.ancho)
    } else {
        1.0
    };
    let ey = if layout.alto > 0 {
        f64::from(imagen.1) / f64::from(layout.alto)
    } else {
        1.0
    };
    (ex, ey)
}

/// El nombre del archivo para una captura, a partir de la fecha.
///
/// Con segundos, porque dos capturas seguidas dentro del mismo minuto son lo
/// normal —se prueba un encuadre, se corrige, se vuelve a sacar— y sin ellos la
/// segunda pisaría a la primera.
pub fn nombre_de_archivo(
    anio: i32,
    mes: u32,
    dia: u32,
    hora: u32,
    minuto: u32,
    segundo: u32,
) -> String {
    format!("Captura {anio:04}-{mes:02}-{dia:02} {hora:02}.{minuto:02}.{segundo:02}.png")
}

/// Toma la captura de todo lo que se ve.
pub fn capturar(destino: &Path) -> Result<Captura, String> {
    let lienzo = crate::pantalla::capturar_pantallas()?;
    let (ancho, alto) = (lienzo.imagen.width(), lienzo.imagen.height());

    lienzo
        .imagen
        .save(destino)
        .map_err(|e| format!("no se pudo guardar {}: {e}", destino.display()))?;

    Ok(Captura {
        ruta: destino.to_path_buf(),
        ancho,
        alto,
        copias: lienzo.copias,
    })
}

/// Recorta la captura a la región elegida y la guarda en `destino`.
///
/// El recorte se hace acá y no con `grim -g` por dos razones: una sola captura en
/// lugar de dos —así lo que se guarda es exactamente el instante que se vio, no
/// uno posterior— y porque la geometría de `grim` está en coordenadas del layout
/// de salidas, que no son las de la pantalla.
pub fn recortar(origen: &Path, region: Region, destino: &Path) -> Result<(), String> {
    // `into_rgba8` no copia nada cuando la imagen ya es RGBA de ocho bits, que
    // es lo que esta aplicación escribe siempre. Convertir acá deja una sola
    // implementación del recorte, la de abajo, en lugar de una por cada tipo de
    // origen.
    let imagen = image::open(origen)
        .map_err(|e| format!("no se pudo leer {}: {e}", origen.display()))?
        .into_rgba8();

    recortar_imagen(&imagen, region, destino)
}

/// Abre la imagen compuesta y devuelve sólo el recorte, en memoria.
///
/// Es la variante sin archivo de `recortar`: el escáner de QR no quiere un PNG
/// en disco, sólo los píxeles de la región para decodificarlos.
pub fn recorte(origen: &Path, region: Region) -> Result<image::RgbaImage, String> {
    let imagen = image::open(origen)
        .map_err(|e| format!("no se pudo leer {}: {e}", origen.display()))?
        .into_rgba8();

    recorte_de_imagen(&imagen, region)
}

/// El recorte de la región, con la imagen ya en memoria.
///
/// La cuenta que comparten `recortar_imagen` y el escáner: ajustar la región a
/// lo que de verdad existe —`recortada_a`— y quedarse sólo con esos píxeles.
pub fn recorte_de_imagen(
    imagen: &image::RgbaImage,
    region: Region,
) -> Result<image::RgbaImage, String> {
    let (ancho, alto) = imagen.dimensions();
    let region = region
        .recortada_a(ancho, alto)
        .ok_or_else(|| "la selección quedó fuera de la imagen".to_string())?;

    // `to_image` copia sólo la región, no la imagen entera.
    Ok(image::imageops::crop_imm(
        imagen,
        region.x as u32,
        region.y as u32,
        region.ancho as u32,
        region.alto as u32,
    )
    .to_image())
}

/// Lo mismo, con la imagen ya en memoria.
///
/// Es por donde salen los píxeles de una pantalla que el lienzo estiró: los de
/// verdad no están en el archivo compuesto, así que no hay nada que abrir.
pub fn recortar_imagen(
    imagen: &image::RgbaImage,
    region: Region,
    destino: &Path,
) -> Result<(), String> {
    let recorte = recorte_de_imagen(imagen, region)?;

    if let Some(padre) = destino.parent() {
        std::fs::create_dir_all(padre)
            .map_err(|e| format!("no se pudo crear {}: {e}", padre.display()))?;
    }

    recorte
        .save(destino)
        .map_err(|e| format!("no se pudo guardar {}: {e}", destino.display()))
}

/// Copia un texto al portapapeles.
///
/// Por `wl-copy` y por las mismas razones que la imagen, incluida la de mandar
/// su salida a `null`: se demoniza para seguir sirviendo el portapapeles después
/// de que este proceso termine, y con los descriptores heredados quien nos llamó
/// se queda esperando un pipe que no se cierra.
pub fn copiar_texto_al_portapapeles(texto: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};

    let mut hijo = Command::new("wl-copy")
        .args(["--type", "text/plain"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("no se pudo ejecutar wl-copy: {e}"))?;

    escribirle(&mut hijo, texto.as_bytes())
}

/// Le pasa los bytes a un hijo por su entrada y lo espera, pase lo que pase.
///
/// **Esperarlo aunque la escritura falle**: soltar un `Child` no lo entierra, así
/// que salir antes del `wait` deja un proceso zombi por cada intento fallido. No
/// es un problema en un proceso que dura tres segundos, pero sí en el hijo suelto
/// del aviso, que puede quedarse un rato largo esperando una respuesta.
fn escribirle(hijo: &mut std::process::Child, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;

    // `take` y no `as_mut`: cerrar la entrada es lo que le dice a `wl-copy` que
    // los datos terminaron. `wait` también la cierra, pero acá se cierra aunque
    // la escritura falle y antes de esperar.
    let escritura = match hijo.stdin.take() {
        Some(mut entrada) => entrada
            .write_all(bytes)
            .map_err(|e| format!("no se pudo escribirle a wl-copy: {e}")),
        None => Err("wl-copy no aceptó la entrada".to_string()),
    };

    let estado = hijo
        .wait()
        .map_err(|e| format!("wl-copy no terminó bien: {e}"));

    escritura?;
    if estado?.success() {
        Ok(())
    } else {
        Err("wl-copy falló".to_string())
    }
}

/// Copia un PNG al portapapeles.
///
/// Por `wl-copy` y no por la API de Tauri: el portapapeles de Tauri maneja texto,
/// y lo que hace útil una captura es poder pegarla como imagen en un chat o un
/// documento. `wl-copy` es el que sabe declarar el tipo `image/png` en Wayland.
pub fn copiar_al_portapapeles(ruta: &Path) -> Result<(), String> {
    use std::process::{Command, Stdio};

    let bytes =
        std::fs::read(ruta).map_err(|e| format!("no se pudo leer {}: {e}", ruta.display()))?;

    let mut hijo = Command::new("wl-copy")
        .args(["--type", "image/png"])
        .stdin(Stdio::piped())
        // La salida va a `null`, y no es cosmético.
        //
        // `wl-copy` se demoniza para seguir sirviendo el portapapeles después de
        // que su padre termina, y ese proceso hereda nuestra salida estándar. Con
        // los descriptores heredados, **quien nos llamó se queda esperando que el
        // pipe se cierre** — y no se cierra mientras el portapapeles tenga la
        // imagen. Desde una terminal se ve como si la herramienta se hubiera
        // colgado; desde un atajo de teclado, como si nunca hubiera terminado.
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("no se pudo ejecutar wl-copy: {e}"))?;

    escribirle(&mut hijo, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dos monitores de 1920x1080, uno a la izquierda del primario.
    ///
    /// Con el origen en negativo a propósito: es donde la traducción se rompe
    /// si alguien se olvida de restarlo, y es un layout que existe —un monitor
    /// puesto a la izquierda es lo más común que hay.
    fn dos() -> Vec<Monitor> {
        vec![
            Monitor::nuevo(
                "DP-1",
                Salida {
                    x: -1920,
                    y: 0,
                    ancho: 1920,
                    alto: 1080,
                },
            ),
            Monitor::nuevo(
                "HDMI-A-1",
                Salida {
                    x: 0,
                    y: 0,
                    ancho: 1920,
                    alto: 1080,
                },
            ),
        ]
    }

    #[test]
    fn el_encuadre_abarca_todas_las_salidas() {
        assert_eq!(
            layout_de(&dos()),
            Salida {
                x: -1920,
                y: 0,
                ancho: 3840,
                alto: 1080
            }
        );
    }

    #[test]
    fn sin_salidas_el_encuadre_es_cero_y_no_un_centinela() {
        // `escala_de` lee el cero como «no sé» y contesta escala uno. Un
        // `i32::MAX` heredado de los mínimos daría una escala absurda.
        assert_eq!(
            layout_de(&[]),
            Salida {
                x: 0,
                y: 0,
                ancho: 0,
                alto: 0
            }
        );
    }

    #[test]
    fn una_geometria_absurda_no_hace_desbordar_el_encuadre() {
        // Los números los informa el compositor. Un desbordamiento acá es un
        // pánico en depuración, o sea la captura perdida por un dato ajeno.
        let salidas = vec![
            Monitor::nuevo(
                "raro",
                Salida {
                    x: i32::MAX - 10,
                    y: 0,
                    ancho: i32::MAX,
                    alto: 1080,
                },
            ),
            Monitor::nuevo(
                "normal",
                Salida {
                    x: i32::MIN + 10,
                    y: 0,
                    ancho: 1920,
                    alto: 1080,
                },
            ),
        ];

        let encuadre = layout_de(&salidas);
        assert_eq!(encuadre.ancho, i32::MAX);
        assert_eq!(encuadre.alto, 1080);
    }

    #[test]
    fn una_salida_entera_se_recorta_donde_esta() {
        let salidas = dos();
        let layout = layout_de(&salidas);

        assert_eq!(
            salidas[0].en_la_captura(layout, (1.0, 1.0)),
            Region {
                x: 0,
                y: 0,
                ancho: 1920,
                alto: 1080
            }
        );
        assert_eq!(
            salidas[1].en_la_captura(layout, (1.0, 1.0)),
            Region {
                x: 1920,
                y: 0,
                ancho: 1920,
                alto: 1080
            }
        );
    }

    #[test]
    fn con_escala_la_salida_se_recorta_en_pixeles_de_verdad() {
        // Una pantalla al 200%: la imagen mide el doble, y pedirla entera tiene
        // que dar los píxeles que existen y no la mitad.
        let salidas = vec![Monitor::nuevo(
            "eDP-1",
            Salida {
                x: 0,
                y: 0,
                ancho: 1920,
                alto: 1080,
            },
        )];
        assert_eq!(
            salidas[0].en_la_captura(layout_de(&salidas), (2.0, 2.0)),
            Region {
                x: 0,
                y: 0,
                ancho: 3840,
                alto: 2160
            }
        );
    }

    #[test]
    fn buscar_una_salida_no_distingue_mayusculas() {
        // El compositor dice `HDMI-A-1` y quien lo teclea escribe `hdmi-a-1`.
        assert_eq!(
            buscar(&dos(), "hdmi-a-1").map(|s| s.nombre.as_str()),
            Ok("HDMI-A-1")
        );
    }

    #[test]
    fn una_salida_que_no_existe_dice_cuales_hay() {
        // El nombre del conector no se muestra en ningún lado del escritorio:
        // sin la lista hay que ir a buscarlo con otra herramienta.
        let error = buscar(&dos(), "VGA-1").expect_err("ésa no está");
        assert!(
            error.contains("DP-1") && error.contains("HDMI-A-1"),
            "{error}"
        );
    }

    #[test]
    fn la_salida_se_reconoce_por_su_rectangulo() {
        // Por geometría y no por el nombre que dé GTK, que en algunos backends
        // es el modelo del monitor y no el conector.
        let salidas = dos();
        assert_eq!(nombre_de(&salidas, salidas[0].area()), Some("DP-1"));
        assert_eq!(
            nombre_de(
                &salidas,
                Salida {
                    x: 7,
                    y: 7,
                    ancho: 800,
                    alto: 600
                }
            ),
            None
        );
    }

    #[test]
    fn llevarla_al_selector_la_deja_donde_el_layout_la_tiene() {
        // Estando en la de la derecha, la otra queda en -1920: ése es el número
        // que hace que pedirla recorte de la mitad izquierda de la captura.
        let salidas = dos();
        let relativa = salidas[0].relativo_a(salidas[1].area());
        assert_eq!((relativa.x, relativa.y), (-1920, 0));
        assert_eq!(relativa.nombre, "DP-1");
    }

    #[test]
    fn arrastrar_en_cualquier_direccion_da_la_misma_region() {
        // Las cuatro formas de seleccionar el mismo rectángulo: desde cada
        // esquina. Sin normalizar, tres de las cuatro llegan con medidas
        // negativas al recorte.
        let esperada = Region {
            x: 10,
            y: 20,
            ancho: 30,
            alto: 40,
        };

        let desde_arriba_izquierda = Region {
            x: 10,
            y: 20,
            ancho: 30,
            alto: 40,
        };
        let desde_arriba_derecha = Region {
            x: 40,
            y: 20,
            ancho: -30,
            alto: 40,
        };
        let desde_abajo_izquierda = Region {
            x: 10,
            y: 60,
            ancho: 30,
            alto: -40,
        };
        let desde_abajo_derecha = Region {
            x: 40,
            y: 60,
            ancho: -30,
            alto: -40,
        };

        for region in [
            desde_arriba_izquierda,
            desde_arriba_derecha,
            desde_abajo_izquierda,
            desde_abajo_derecha,
        ] {
            assert_eq!(
                region.normalizada(),
                esperada,
                "arrastrando desde {region:?}"
            );
        }
    }

    #[test]
    fn una_seleccion_que_se_pasa_del_borde_se_recorta() {
        // El puntero llega más allá de la imagen; la imagen no.
        let region = Region {
            x: 1800,
            y: 1000,
            ancho: 400,
            alto: 400,
        };
        assert_eq!(
            region.recortada_a(1920, 1080),
            Some(Region {
                x: 1800,
                y: 1000,
                ancho: 120,
                alto: 80
            })
        );
    }

    #[test]
    fn una_seleccion_que_empieza_afuera_tambien() {
        let region = Region {
            x: -50,
            y: -50,
            ancho: 200,
            alto: 200,
        };
        assert_eq!(
            region.recortada_a(1920, 1080),
            Some(Region {
                x: 0,
                y: 0,
                ancho: 150,
                alto: 150
            })
        );
    }

    #[test]
    fn una_seleccion_vacia_no_es_una_region() {
        // Un clic sin arrastrar, y una selección enteramente fuera de la imagen.
        // Devolver una región de cero píxeles haría que el recorte paniqueara o
        // guardara un archivo vacío.
        assert_eq!(
            Region {
                x: 10,
                y: 10,
                ancho: 0,
                alto: 0
            }
            .recortada_a(1920, 1080),
            None
        );
        assert_eq!(
            Region {
                x: 10,
                y: 10,
                ancho: 50,
                alto: 0
            }
            .recortada_a(1920, 1080),
            None
        );
        assert_eq!(
            Region {
                x: 5000,
                y: 5000,
                ancho: 10,
                alto: 10
            }
            .recortada_a(1920, 1080),
            None
        );
        assert_eq!(
            Region {
                x: -100,
                y: -100,
                ancho: 50,
                alto: 50
            }
            .recortada_a(1920, 1080),
            None
        );
    }

    #[test]
    fn la_region_completa_sobrevive_intacta() {
        let region = Region {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1080,
        };
        assert_eq!(region.recortada_a(1920, 1080), Some(region));
    }

    /// El recorte de verdad, sobre una imagen conocida.
    ///
    /// Se arma un PNG con cuatro cuadrantes de colores distintos y se recorta uno:
    /// así el test comprueba no sólo el tamaño sino **que se recortó el pedazo
    /// correcto**. Con un solo color, invertir dos coordenadas pasaría inadvertido.
    #[test]
    fn se_recorta_el_pedazo_correcto() {
        let dir = std::env::temp_dir().join(format!("vsk-shot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("crear el directorio");
        let origen = dir.join("origen.png");
        let destino = dir.join("recorte.png");

        // 100x100: arriba-izq rojo, arriba-der verde, abajo-izq azul, abajo-der blanco.
        let mut imagen = image::RgbImage::new(100, 100);
        for (x, y, pixel) in imagen.enumerate_pixels_mut() {
            *pixel = match (x < 50, y < 50) {
                (true, true) => image::Rgb([255, 0, 0]),
                (false, true) => image::Rgb([0, 255, 0]),
                (true, false) => image::Rgb([0, 0, 255]),
                (false, false) => image::Rgb([255, 255, 255]),
            };
        }
        imagen.save(&origen).expect("guardar el origen");

        // Un rectángulo **asimétrico y no cuadrado**, dentro del cuadrante verde,
        // y seleccionado desde la esquina opuesta para que pase por la
        // normalización.
        //
        // Las dos cosas importan: con un cuadrado en posición simétrica —lo que
        // este test tenía al principio— invertir `x` e `y` daba exactamente el
        // mismo recorte y el test pasaba igual. Así, invertirlas cae en el
        // cuadrante azul y con las medidas al revés.
        let region = Region {
            x: 90,
            y: 50,
            ancho: -30,
            alto: -40,
        };
        recortar(&origen, region, &destino).expect("recortar");

        let recorte = image::open(&destino).expect("leer el recorte").to_rgb8();
        assert_eq!(
            recorte.dimensions(),
            (30, 40),
            "el ancho y el alto no son intercambiables"
        );
        assert_eq!(
            *recorte.get_pixel(15, 20),
            image::Rgb([0, 255, 0]),
            "se recortó otro pedazo de la imagen"
        );

        // Y una selección fuera de la imagen no escribe nada.
        let afuera = Region {
            x: 500,
            y: 500,
            ancho: 10,
            alto: 10,
        };
        assert!(recortar(&origen, afuera, &dir.join("no.png")).is_err());
        assert!(!dir.join("no.png").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── Varias pantallas ────────────────────────────────────────────────

    /// Dos monitores de 1920x1080 apilados en vertical: el layout de la máquina
    /// donde apareció el bug. La composición de `grim` mide 1920x2160 y la
    /// ventana del selector 1920x1080.
    fn apilados() -> (Salida, Salida, (f64, f64)) {
        let arriba = Salida {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1080,
        };
        let abajo = Salida {
            x: 0,
            y: 1080,
            ancho: 1920,
            alto: 1080,
        };
        let escala = escala_de((1920, 2160), Salida::entera(1920, 2160));
        (arriba, abajo, escala)
    }

    #[test]
    fn el_bug_de_los_dos_monitores() {
        // **Éste es el test del error reportado.** Un recorte hecho en la
        // pantalla de abajo salía de la de arriba, porque la selección llegaba
        // en coordenadas de la ventana y se usaba como coordenadas de la
        // captura sin sumar el origen de la salida.
        let (arriba, abajo, escala) = apilados();
        let seleccion = Region {
            x: 100,
            y: 40,
            ancho: 300,
            alto: 200,
        };

        // En la pantalla de arriba, el origen es cero y no cambia nada.
        assert_eq!(
            seleccion.en_la_captura(arriba, escala),
            Region {
                x: 100,
                y: 40,
                ancho: 300,
                alto: 200
            }
        );

        // En la de abajo, la misma selección tiene que caer 1080 más abajo.
        assert_eq!(
            seleccion.en_la_captura(abajo, escala),
            Region {
                x: 100,
                y: 1120,
                ancho: 300,
                alto: 200
            },
            "la selección de la pantalla de abajo se recortó de la de arriba"
        );
    }

    #[test]
    fn las_dos_pantallas_no_se_pisan() {
        // Cualquier punto de una salida cae dentro de su mitad de la captura y
        // nunca en la otra. Es la propiedad que el bug rompía.
        let (arriba, abajo, escala) = apilados();
        for y in [0, 1, 540, 1079] {
            let r = Region {
                x: 10,
                y,
                ancho: 20,
                alto: 1,
            };
            let en_arriba = r.en_la_captura(arriba, escala);
            let en_abajo = r.en_la_captura(abajo, escala);
            assert!(
                en_arriba.y < 1080,
                "{en_arriba:?} se fue a la pantalla de abajo"
            );
            assert!(
                en_abajo.y >= 1080,
                "{en_abajo:?} se fue a la pantalla de arriba"
            );
        }
    }

    #[test]
    fn tambien_funciona_lado_a_lado() {
        // El otro layout habitual. Acá el que se corre es el eje x.
        let derecha = Salida {
            x: 1920,
            y: 0,
            ancho: 1920,
            alto: 1080,
        };
        let escala = escala_de((3840, 1080), Salida::entera(3840, 1080));
        assert_eq!(
            Region {
                x: 5,
                y: 5,
                ancho: 100,
                alto: 100
            }
            .en_la_captura(derecha, escala),
            Region {
                x: 1925,
                y: 5,
                ancho: 100,
                alto: 100
            }
        );
    }

    #[test]
    fn una_sola_pantalla_no_cambia_nada() {
        // El caso más común tiene que seguir dando exactamente lo mismo que
        // antes del arreglo: origen en cero y escala uno.
        let sola = Salida::entera(1920, 1080);
        let escala = escala_de((1920, 1080), Salida::entera(1920, 1080));
        assert_eq!(escala, (1.0, 1.0));
        let r = Region {
            x: 33,
            y: 77,
            ancho: 200,
            alto: 150,
        };
        assert_eq!(r.en_la_captura(sola, escala), r);
    }

    #[test]
    fn una_pantalla_hidpi_multiplica() {
        // Escala 2: el layout mide 1920x1080 en unidades lógicas y la captura
        // sale de 3840x2160. Sin multiplicar, el recorte saldría del cuadrante
        // de arriba a la izquierda y a la mitad de tamaño.
        let escala = escala_de((3840, 2160), Salida::entera(1920, 1080));
        assert_eq!(escala, (2.0, 2.0));
        assert_eq!(
            Region {
                x: 100,
                y: 50,
                ancho: 300,
                alto: 200
            }
            .en_la_captura(Salida::entera(1920, 1080), escala),
            Region {
                x: 200,
                y: 100,
                ancho: 600,
                alto: 400
            }
        );
    }

    #[test]
    fn la_traduccion_normaliza_primero() {
        // Arrastrando hacia arriba, la selección llega con medidas negativas. Si
        // se multiplicaran sin normalizar, el resultado tendría un ancho
        // negativo y el recorte fallaría sin decir por qué.
        let (_, abajo, escala) = apilados();
        let arrastre_al_reves = Region {
            x: 400,
            y: 240,
            ancho: -300,
            alto: -200,
        };
        assert_eq!(
            arrastre_al_reves.en_la_captura(abajo, escala),
            Region {
                x: 100,
                y: 1120,
                ancho: 300,
                alto: 200
            }
        );
    }

    #[test]
    fn un_layout_de_cero_no_divide_por_cero() {
        // Si la consulta a GDK devolviera un layout vacío, la escala tiene que
        // salir uno y no NaN: con NaN el recorte pide coordenadas inventadas.
        assert_eq!(escala_de((1920, 1080), Salida::entera(0, 0)), (1.0, 1.0));
    }

    #[test]
    fn una_salida_a_la_izquierda_del_origen() {
        // El layout no siempre empieza en (0, 0): un monitor a la izquierda del
        // primario tiene x negativo, y `grim` compone desde la esquina mínima.
        // Quedándose sólo con los máximos, el ancho salía mal y el recorte pedía
        // coordenadas negativas.
        let layout = Salida {
            x: -1920,
            y: 0,
            ancho: 3840,
            alto: 1080,
        };
        let izquierda = Salida {
            x: -1920,
            y: 0,
            ancho: 1920,
            alto: 1080,
        };
        let primaria = Salida {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1080,
        };
        let escala = escala_de((3840, 1080), layout);
        assert_eq!(escala, (1.0, 1.0));

        let seleccion = Region {
            x: 10,
            y: 20,
            ancho: 100,
            alto: 50,
        };

        // La de la izquierda es la que aporta el arranque de la imagen.
        assert_eq!(
            seleccion.en_la_captura(izquierda.relativa_a(layout), escala),
            Region {
                x: 10,
                y: 20,
                ancho: 100,
                alto: 50
            }
        );
        // Y la primaria queda desplazada 1920, no en cero.
        assert_eq!(
            seleccion.en_la_captura(primaria.relativa_a(layout), escala),
            Region {
                x: 1930,
                y: 20,
                ancho: 100,
                alto: 50
            }
        );
    }

    #[test]
    fn una_salida_arriba_del_origen() {
        // El mismo caso en vertical, que es el layout de la máquina del reporte
        // pero con el monitor externo puesto arriba en coordenadas negativas.
        let layout = Salida {
            x: 0,
            y: -1080,
            ancho: 1920,
            alto: 2160,
        };
        let arriba = Salida {
            x: 0,
            y: -1080,
            ancho: 1920,
            alto: 1080,
        };
        let abajo = Salida {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1080,
        };
        let escala = escala_de((1920, 2160), layout);
        let r = Region {
            x: 5,
            y: 5,
            ancho: 40,
            alto: 40,
        };

        assert_eq!(r.en_la_captura(arriba.relativa_a(layout), escala).y, 5);
        assert_eq!(r.en_la_captura(abajo.relativa_a(layout), escala).y, 1085);
    }

    #[test]
    fn con_escala_fraccionaria_manda_el_borde() {
        // Escala 1.25, que es la de una portátil común. El tamaño sale de restar
        // los dos bordes ya transformados: escalando el ancho por su cuenta,
        // `[2, 4)` daba un borde derecho distinto del que le corresponde.
        let escala = escala_de((2560, 1600), Salida::entera(2048, 1280));
        assert_eq!(escala, (1.25, 1.25));

        let sola = Salida::entera(2048, 1280);
        let r = Region {
            x: 2,
            y: 2,
            ancho: 2,
            alto: 2,
        }
        .en_la_captura(sola, escala);

        // Bordes: round(2*1.25)=3 y round(4*1.25)=5, así que el ancho es 2.
        assert_eq!(
            r,
            Region {
                x: 3,
                y: 3,
                ancho: 2,
                alto: 2
            }
        );

        // Y el borde derecho del recorte cae donde cae el borde transformado, que
        // es la propiedad que importa: dos regiones pegadas siguen pegadas.
        let a = Region {
            x: 0,
            y: 0,
            ancho: 3,
            alto: 1,
        }
        .en_la_captura(sola, escala);
        let b = Region {
            x: 3,
            y: 0,
            ancho: 3,
            alto: 1,
        }
        .en_la_captura(sola, escala);
        assert_eq!(
            a.x + a.ancho,
            b.x,
            "quedó un hueco o un solape entre dos regiones pegadas"
        );
    }

    #[test]
    fn el_nombre_lleva_la_hora_con_segundos() {
        // Sin segundos, dos capturas del mismo minuto se pisan — y probar un
        // encuadre, corregirlo y volver a sacar es el caso normal.
        assert_eq!(
            nombre_de_archivo(2026, 8, 26, 9, 5, 3),
            "Captura 2026-08-26 09.05.03.png"
        );
        assert_ne!(
            nombre_de_archivo(2026, 8, 26, 9, 5, 3),
            nombre_de_archivo(2026, 8, 26, 9, 5, 4)
        );
    }

    /// 100x100: arriba-izq rojo, arriba-der verde, abajo-izq azul, abajo-der blanco.
    fn cuadrantes() -> image::RgbaImage {
        image::RgbaImage::from_fn(100, 100, |x, y| match (x < 50, y < 50) {
            (true, true) => image::Rgba([255, 0, 0, 255]),
            (false, true) => image::Rgba([0, 255, 0, 255]),
            (true, false) => image::Rgba([0, 0, 255, 255]),
            (false, false) => image::Rgba([255, 255, 255, 255]),
        })
    }

    #[test]
    fn el_recorte_en_memoria_devuelve_el_pedazo_pedido() {
        let region = Region {
            x: 50,
            y: 0,
            ancho: 30,
            alto: 20,
        };
        let recorte = recorte_de_imagen(&cuadrantes(), region).expect("recortar");
        assert_eq!(recorte.dimensions(), (30, 20));
        assert_eq!(*recorte.get_pixel(0, 0), image::Rgba([0, 255, 0, 255]));
    }

    #[test]
    fn el_recorte_en_memoria_de_una_region_fuera_de_la_imagen_es_un_error() {
        let region = Region {
            x: 500,
            y: 500,
            ancho: 30,
            alto: 20,
        };
        let error = recorte_de_imagen(&cuadrantes(), region).unwrap_err();
        assert!(error.contains("fuera de la imagen"), "{error}");
    }

    #[test]
    fn el_recorte_desde_archivo_lee_el_png_y_devuelve_la_region() {
        let dir = std::env::temp_dir().join(format!("vsk-shot-recorte-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("crear el directorio");
        let origen = dir.join("origen.png");
        cuadrantes().save(&origen).expect("guardar el origen");

        let region = Region {
            x: 0,
            y: 50,
            ancho: 40,
            alto: 10,
        };
        let recorte = recorte(&origen, region).expect("recortar");
        assert_eq!(recorte.dimensions(), (40, 10));
        assert_eq!(*recorte.get_pixel(0, 0), image::Rgba([0, 0, 255, 255]));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_recorte_desde_archivo_con_una_ruta_inexistente_nombra_la_ruta() {
        let ruta = std::env::temp_dir().join("vsk-shot-no-existe-jamas.png");
        let region = Region {
            x: 0,
            y: 0,
            ancho: 10,
            alto: 10,
        };
        let error = recorte(&ruta, region).unwrap_err();
        assert!(error.contains("vsk-shot-no-existe-jamas.png"), "{error}");
    }
}
