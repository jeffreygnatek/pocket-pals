// Shared ABI, called serially by the platform's native UI loop.
use crate::{
    core::{model::*, Action, Playback},
    renderer::Renderer,
};
use std::ffi::{c_char, c_void, CString};

struct Player {
    pets: Vec<Profile>,
    names: Vec<CString>,
    renderer: Renderer,
    playback: Playback,
}
extern "C" {
    fn pp_run() -> i32;
}
pub fn run() {
    let code = unsafe { pp_run() };
    if code != 0 {
        std::process::exit(code);
    }
}
#[no_mangle]
unsafe extern "C" fn pp_start(layer: *mut c_void, size: u32) -> *mut Player {
    let pets = crate::load();
    let names = pets
        .iter()
        .map(|p| CString::new(p.name.as_str()).unwrap())
        .collect();
    let Some(mut renderer) = Renderer::new(layer, size) else {
        return std::ptr::null_mut();
    };
    renderer.swap(Mesh::new(&pets[0]));
    Box::into_raw(Box::new(Player {
        pets,
        names,
        renderer,
        playback: Playback::new(),
    }))
}
#[no_mangle]
extern "C" fn pp_name(player: &Player, index: usize) -> *const c_char {
    player
        .names
        .get(index)
        .map_or(std::ptr::null(), |s| s.as_ptr())
}
#[no_mangle]
extern "C" fn pp_frame(player: &mut Player, event: i32, index: usize) -> f64 {
    let playback = &mut player.playback;
    match event {
        1 if index < player.pets.len() => {
            if playback.selected != index {
                player.renderer.swap(Mesh::new(&player.pets[index]));
            }
            playback.select(index);
        }
        2 => playback.play(Action::Nap),
        3 => playback.play(Action::Hop),
        4 => playback.play(Action::Settle),
        _ => {}
    }
    let (motion, delay) = playback.frame();
    if player.renderer.draw(motion) {
        delay
    } else {
        0.5
    }
}
#[cfg(not(target_os = "macos"))]
#[no_mangle]
extern "C" fn pp_pixels(player: &Player) -> *const u8 {
    player.renderer.pixels.as_ptr()
}
#[no_mangle]
unsafe extern "C" fn pp_stop(player: *mut Player) {
    if !player.is_null() {
        drop(Box::from_raw(player));
    }
}
