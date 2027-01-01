//! Astra's pixel art: one frame at a time, shown at whole-number sizes.
use rune::Pixels;
use std::cell::Cell;

pub const FRAMES: usize = 12;
pub const FRAME: f64 = 0.14;
const ICON: usize = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose { Press, Squat, Deadlift, Rest = 5, Record, Bench, Pullup, Treadmill = 10 }

pub struct Sheet { w: usize, data: Vec<u8> }

impl Sheet {
    fn decode(bytes: &[u8]) -> Sheet {
        let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
        d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        // Built into the program and drawn in a test, so failing to read it is a build mistake.
        let mut r = d.read_info().expect("built-in art");
        let mut data = vec![0; r.output_buffer_size().expect("built-in art")];
        let info = r.next_frame(&mut data).expect("built-in art");
        Sheet { w: info.width as usize, data }
    }

    fn cell(&self, w: usize, h: usize, column: usize, line: usize) -> Vec<u8> {
        (line * h..(line + 1) * h).flat_map(|y| { let i = (y * self.w + column * w) * 4; &self.data[i..i + w * 4] }).copied().collect()
    }
}

pub struct Art {
    clawd: Sheet,
    pub picture: Pixels,
    shown: Cell<(usize, usize)>,
    icons: [Pixels; 5],
}

impl Art {
    pub fn load() -> Art {
        let icons = Sheet::decode(include_bytes!("../assets/icons.png"));
        let icon = |line| { let p = Pixels::new(); p.set(ICON as u32, ICON as u32, icons.cell(ICON, ICON, 0, line)); p };
        Art { clawd: Sheet::decode(include_bytes!("../assets/clawd.png")), picture: Pixels::new(), shown: Cell::new((usize::MAX, 0)), icons: [icon(8), icon(7), icon(6), icon(9), icon(10)] }
    }

    pub fn pose(&self, pose: Pose, frame: usize) {
        let want = (pose as usize, frame % FRAMES);
        if self.shown.replace(want) != want {
            self.picture.set(80, 64, self.clawd.cell(80, 64, want.1, want.0));
        }
    }

    pub fn icon(&self, i: usize) -> &Pixels {
        &self.icons[i]
    }
}
