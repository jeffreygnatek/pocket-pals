mod gpu;
pub mod preview;
use crate::core::model::*;

pub struct Renderer {
    #[cfg(target_os = "macos")]
    gpu: gpu::Gpu,
    #[cfg(not(target_os = "macos"))]
    gpu: Option<gpu::Gpu>,
    #[cfg(not(target_os = "macos"))]
    mesh: Mesh,
    #[cfg(not(target_os = "macos"))]
    size: usize,
    #[cfg(not(target_os = "macos"))]
    pub pixels: Vec<u8>,
}

#[cfg(target_os = "macos")]
impl Renderer {
    pub unsafe fn new(layer: *mut std::ffi::c_void, size: u32) -> Option<Self> {
        Some(Self {
            gpu: gpu::Gpu::new(layer, size)?,
        })
    }
    pub fn swap(&mut self, mesh: Mesh) {
        self.gpu.swap(&mesh);
    }
    pub fn draw(&mut self, motion: Motion) -> bool {
        self.gpu.draw(pose(motion))
    }
}

#[cfg(not(target_os = "macos"))]
impl Renderer {
    pub unsafe fn new(layer: *mut std::ffi::c_void, size: u32) -> Option<Self> {
        let gpu = if std::env::var_os("POCKET_PALS_SOFTWARE").is_some() {
            None
        } else {
            gpu::Gpu::new(layer, size)
        };
        if gpu.is_none() {
            eprintln!("Pocket Pals: software renderer");
        }
        Some(Self {
            gpu,
            mesh: Mesh::default(),
            size: size as usize,
            pixels: vec![0; (size * size * 4) as usize],
        })
    }
    pub fn swap(&mut self, mesh: Mesh) {
        if let Some(gpu) = &mut self.gpu {
            gpu.swap(&mesh);
        }
        self.mesh = mesh;
    }
    pub fn draw(&mut self, motion: Motion) -> bool {
        if let Some(gpu) = &mut self.gpu {
            if gpu.draw(pose(motion), &mut self.pixels) {
                return true;
            }
            eprintln!("GPU readback failed, using software rendering.");
            self.gpu = None;
        }
        // Cairo and UpdateLayeredWindow both consume premultiplied BGRA.
        let mut data = preview::raster(&self.mesh, motion, self.size, false);
        for rgba in data.as_chunks_mut::<4>().0 {
            rgba.swap(0, 2);
            let a = rgba[3] as u16;
            for c in &mut rgba[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8;
            }
        }
        self.pixels.copy_from_slice(&data);
        true
    }
}

#[cfg(all(test, not(target_os = "macos")))]
#[test]
fn software_frames_are_transparent_and_premultiplied() {
    let mut renderer = Renderer {
        gpu: None,
        mesh: Mesh::default(),
        size: 192,
        pixels: vec![0; 192 * 192 * 4],
    };
    for profile in crate::load() {
        renderer.swap(Mesh::new(&profile));
        assert!(renderer.draw(Motion::default()));
        assert!(renderer
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .all(|&[b, g, r, a]| b.max(g).max(r) <= a));
        assert_eq!(&renderer.pixels[..4], &[0; 4]);
        assert_eq!(renderer.pixels[4 * (96 + 192 * 96) + 3], 255);
    }
}
