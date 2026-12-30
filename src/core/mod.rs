pub mod model;
use model::Motion;
use std::{f32::consts::PI, time::Instant};

pub struct Playback {
    action: Action,
    started: Instant,
    pub selected: usize,
}

impl Playback {
    pub fn new() -> Self {
        Self {
            action: Action::Settle,
            started: Instant::now(),
            selected: 0,
        }
    }
    pub fn select(&mut self, index: usize) {
        self.selected = index;
        if !matches!(self.action, Action::Nap) {
            self.play(Action::Settle);
        }
    }
    pub fn play(&mut self, action: Action) {
        self.action = action;
        self.started = Instant::now();
    }
    pub fn frame(&self) -> (Motion, f64) {
        sample(self.action, self.started.elapsed().as_secs_f32())
    }
}
#[derive(Clone, Copy)]
pub enum Action {
    Settle,
    Nap,
    Hop,
}

fn sample(action: Action, t: f32) -> (Motion, f64) {
    let mut m = Motion::default();
    if matches!(action, Action::Nap) {
        m.blink = 1.;
        m.tilt = 0.12;
        m.squash = 0.1;
        return (m, 0.);
    }
    if matches!(action, Action::Hop) && t < 0.76 {
        let u = ((t - 0.12) / 0.42).clamp(0., 1.);
        m.lift = 0.061 * (PI * u).sin();
        m.tilt = -0.135 * (PI * u).sin();
        m.squash = if t < 0.12 {
            0.076 * (PI * t / 0.12).sin()
        } else if t > 0.54 {
            0.084 * (PI * (t - 0.54) / 0.22).sin()
        } else {
            0.035 * (PI * u).sin()
        };
        m.tail = 0.21 * (PI * t / 0.76).sin();
        m.blink = if (0.14..0.53).contains(&t) { 1. } else { 0. };
        return (m, 1. / 30.);
    }
    // Between blinks there is no running render loop.
    let t = if matches!(action, Action::Hop) {
        t - 0.76
    } else {
        t
    };
    let phase = t % 10.;
    let (age, next, side) = if phase < 4.2 {
        (phase, 4.2, 1.)
    } else {
        (phase - 4.2, 10., -1.)
    };
    if age < 1.35 {
        let wave = (PI * age / 1.35).sin().powi(2);
        m.tilt = side * 0.078 * wave;
        m.yaw = side * 0.081 * wave;
        m.tail = 0.15 * wave;
        m.squash = 0.018 * wave;
        m.blink = (1.4 - (age - 0.59).abs() * 11.).clamp(0., 1.);
        return (
            m,
            if (0.38..0.79).contains(&age) {
                1. / 30.
            } else {
                1. / 14.
            },
        );
    }
    (m, (next - phase) as f64)
}
#[test]
fn naps_and_idle_are_quiet() {
    assert_eq!(sample(Action::Nap, 100.).1, 0.);
    assert!(sample(Action::Settle, 2.).1 > 2.);
    assert!(sample(Action::Hop, 0.31).0.lift > 0.05);
}

#[test]
fn swaps_preserve_naps() {
    let mut play = Playback::new();
    play.play(Action::Nap);
    play.select(1);
    assert_eq!(play.selected, 1);
    assert_eq!(play.frame().1, 0.);
    play.play(Action::Hop);
    assert!(play.frame().1 > 0.);
}
