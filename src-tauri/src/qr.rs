//! Decodificación local de códigos QR.
//!
//! Nada de esto sale a la red: se lee la imagen que ya está en memoria —el
//! recorte de pantalla que eligió la persona— y se decodifica acá mismo. Es una
//! cuestión de privacidad: un QR puede llevar un enlace, y mandarlo a un
//! servicio para que lo lea sería filtrar justo lo que se está mirando.
//!
//! El contenido de un QR es dato ajeno y puede ser hostil —una URL a un sitio
//! trampa, una orden de conexión wifi—, así que esta capa **sólo devuelve el
//! texto**. Abrir, ejecutar o conectar con eso es decisión de quien mira, nunca
//! algo que pase solo.

use image::RgbaImage;

/// Decodifica todos los códigos QR que haya en la imagen.
///
/// Devuelve el texto de cada uno, en el orden en que el detector los entrega.
/// Una imagen sin ningún QR devuelve una lista vacía: no es un error, es que ahí
/// no había nada que leer. Un código que el detector ubica pero no logra
/// decodificar —dañado, tapado a medias— se saltea en lugar de tumbar a los
/// demás: con varios en pantalla, uno ilegible no tiene por qué esconder a los
/// que sí se leen.
pub fn decodificar(imagen: &RgbaImage) -> Vec<String> {
    // El detector sólo mira contraste, así que el color no aporta nada: se pasa
    // a luma. La conversión vive en el núcleo de `image`, que ya está presente,
    // y no hace falta habilitar ningún formato para ella.
    let gris = image::DynamicImage::ImageRgba8(imagen.clone()).into_luma8();
    decodificar_luma(&gris)
}

/// El paso sobre luma, aislado para poder probarlo sin armar un RGBA.
fn decodificar_luma(gris: &image::GrayImage) -> Vec<String> {
    let (ancho, alto) = gris.dimensions();

    // `prepare_from_greyscale` y no la ruta `From<GrayImage>` de rqrr: esa pide
    // la feature `image` del crate, que arrastraría los formatos por omisión de
    // `image` —jpeg, gif y el resto— a todo el binario por unificación de
    // features. Acá el luma ya está en la mano, así que se lo damos crudo y rqrr
    // queda sin esa dependencia.
    let mut preparada =
        rqrr::PreparedImage::prepare_from_greyscale(ancho as usize, alto as usize, |x, y| {
            gris.get_pixel(x as u32, y as u32)[0]
        });

    preparada
        .detect_grids()
        .into_iter()
        .filter_map(|cuadricula| cuadricula.decode().ok().map(|(_meta, contenido)| contenido))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cargar(bytes: &[u8]) -> RgbaImage {
        image::load_from_memory(bytes).unwrap().into_rgba8()
    }

    #[test]
    fn decodifica_un_qr_conocido_de_una_imagen_fija() {
        let imagen = cargar(include_bytes!("../tests/fixtures/qr-vasakos.png"));
        assert_eq!(
            decodificar(&imagen),
            vec!["https://vasak.net.ar/".to_string()]
        );
    }

    #[test]
    fn una_imagen_sin_qr_devuelve_una_lista_vacia() {
        let blanca = RgbaImage::from_pixel(64, 64, image::Rgba([255, 255, 255, 255]));
        assert!(decodificar(&blanca).is_empty());
    }

    #[test]
    fn decodifica_todos_los_qr_cuando_hay_dos_en_la_imagen() {
        // Se arma un lienzo con los dos fixtures lado a lado.
        let a = cargar(include_bytes!("../tests/fixtures/qr-vasakos.png"));
        let b = cargar(include_bytes!("../tests/fixtures/qr-shot.png"));
        let mut imagen = RgbaImage::from_pixel(
            a.width() + b.width(),
            a.height().max(b.height()),
            image::Rgba([255, 255, 255, 255]),
        );
        image::imageops::overlay(&mut imagen, &a, 0, 0);
        image::imageops::overlay(&mut imagen, &b, a.width() as i64, 0);
        let mut textos = decodificar(&imagen);
        textos.sort();
        assert_eq!(
            textos,
            vec![
                "https://vasak.net.ar/".to_string(),
                "https://vasak.net.ar/shot".to_string()
            ]
        );
    }
}
