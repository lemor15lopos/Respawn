//! Lo que solo hay en Windows: la tarjeta gráfica, la captura y el visor.
#[cfg_attr(feature = "prueba", allow(dead_code))]
pub mod camara;
pub mod captura;
pub mod cod;
pub mod deco;
pub mod gpu;
pub mod muestra;
pub mod recibe;
pub mod sonido;
pub mod transmite;

#[cfg(test)]
mod pruebas {
    use super::{cod::*, deco::*, gpu::*};
    use crate::{marca, video::*};
    use std::time::Instant;
    use windows::Win32::Graphics::{Direct3D11::*, Dxgi::Common::*};

    fn dibujo(w: usize, h: usize, n: usize) -> Vec<u8> {
        let mut b = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                let v = if ((x + n * 6) / 8 + y / 8) % 2 == 0 { 200 } else { 40 };
                b.extend(if x < w / 2 { [220, 60, 30, 255] } else { [v, v, v, 255] });
            }
        }
        marca::poner(&mut b, w, h, n as u32 * 1000 + 7);
        b
    }

    #[test]
    fn grafica_va_y_vuelve() {
        let Some(g) = Gpu::pedir() else { return println!("sin gráfica") };
        for (w, h) in [(1920u32, 1080u32), (1366, 768), (640, 362)] {
            let de = g.textura((w, h), DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET | D3D11_BIND_SHADER_RESOURCE).unwrap();
            let nv = g.textura((w, h), DXGI_FORMAT_NV12, D3D11_BIND_RENDER_TARGET).unwrap();
            let c = Conversor::new(&g, (w, h), (w, h), true).unwrap();
            let mut cod = match Cod::new(&g, (w, h), 60, 10_000_000) {
                Ok(c) => c,
                Err(e) => return println!("sin codificador: {e}"),
            };
            let (mut d, mut suave) = (Deco::new(&g).unwrap(), openh264::decoder::Decoder::new().unwrap());
            let mini = (w / 2 & !1, h / 2 & !1);
            let (sale, lee) = (g.textura(mini, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET).unwrap(), g.lectura(mini, DXGI_FORMAT_B8G8R8A8_UNORM).unwrap());
            let mut otro: Option<Conversor> = None;
            let (mut bytes, mut vistas, mut tc, mut td) = (0, 0, 0.0, 0.0);
            for n in 0..40usize {
                let b = dibujo(w as usize, h as usize, n);
                unsafe { g.c.UpdateSubresource(&de, 0, None, b.as_ptr().cast(), w * 4, 0) };
                c.pasar(&g, &de, 0, (w, h), &nv, encajar((w, h), (w, h))).unwrap();
                let t = Instant::now();
                let l = cod.pasar(&nv, n == 20).unwrap();
                tc += t.elapsed().as_secs_f64();
                assert!(!l.is_empty(), "{n}: el codificador retrasa las imágenes");
                for x in l {
                    bytes += x.len();
                    assert_eq!(es_clave(&x), n == 0 || n == 20, "{n}");
                    assert_eq!(con_cabecera(&x), n == 0 || n == 20, "{n}");
                    assert_eq!(partes(&x).find(|p| p[0] & 31 == 7).map_or(66, |p| p[1]), 66);
                    {
                        use openh264::formats::YUVSource;
                        let y = suave.decode(&x).unwrap().expect("OpenH264 no la entiende");
                        assert_eq!(y.dimensions(), (w as usize, h as usize));
                    }
                    let t = Instant::now();
                    let cara = d.pasar(&x).unwrap();
                    td += t.elapsed().as_secs_f64();
                    let Some(cara) = cara else { panic!("{n}: el descodificador retrasa las imágenes") };
                    assert_eq!(cara.tam, (w, h));
                    let mut q = D3D11_TEXTURE2D_DESC::default();
                    unsafe { cara.t.GetDesc(&mut q) };
                    let o = otro.get_or_insert_with(|| Conversor::new(&g, (q.Width, q.Height), mini, false).unwrap());
                    o.pasar(&g, &cara.t, cara.trozo, cara.tam, &sale, encajar(cara.tam, mini)).unwrap();
                    let mut v = vec![0u8; (mini.0 * mini.1 * 4) as usize];
                    g.leer(&sale, &lee, |p, paso| {
                        for y in 0..mini.1 as usize {
                            let f = unsafe { std::slice::from_raw_parts(p.add(y * paso), mini.0 as usize * 4) };
                            v[y * mini.0 as usize * 4..][..mini.0 as usize * 4].copy_from_slice(f);
                        }
                    }).unwrap();
                    assert_eq!(marca::leer(&v, mini.0 as usize, mini.1 as usize), Some(n as u32 * 1000 + 7), "{w}x{h} imagen {n}");
                    let p = &v[((mini.1 * 3 / 4 * mini.0 + mini.0 / 4) * 4) as usize..][..3];
                    assert!(p[0].abs_diff(220) < 9 && p[1].abs_diff(60) < 9 && p[2].abs_diff(30) < 9, "colores {p:?}");
                    vistas += 1;
                }
            }
            println!("{w}x{h}: {vistas} imágenes, {} KB, codificar {:.2} ms, descodificar {:.2} ms, superficies de {}x{}", bytes / 1024, tc * 1000.0 / 40.0, td * 1000.0 / vistas as f64, otro.as_ref().unwrap().de.0, otro.as_ref().unwrap().de.1);
        }
    }
}
