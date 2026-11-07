use horizon_switch::ui::{HEIGHT, Model, Painter, Surface, WIDTH};
use std::{fs::File, io::Write};

struct Frame(Vec<u8>);
impl Surface for &mut Frame {
    fn pixel(&mut self, x: i32, y: i32, rgb: u32) {
        if x < 0 || y < 0 || x >= WIDTH as i32 || y >= HEIGHT as i32 {
            return;
        }
        let i = (y as usize * WIDTH + x as usize) * 3;
        self.0[i..i + 3].copy_from_slice(&[(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]);
    }
}
fn main() -> std::io::Result<()> {
    let path = std::env::args().nth(1).expect("output PPM path");
    let mut frame = Frame(vec![0; WIDTH * HEIGHT * 3]);
    Painter::new(&mut frame).draw(&Model::default());
    let mut out = File::create(path)?;
    write!(out, "P6\n{WIDTH} {HEIGHT}\n255\n")?;
    out.write_all(&frame.0)
}
