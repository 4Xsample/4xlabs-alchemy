use std::{
    ffi::{c_int, c_void},
    fs::File,
    io::{self, Read},
    os::fd::AsRawFd,
    ptr::NonNull,
};

unsafe extern "C" {
    fn open_mux(fd: c_int) -> *mut c_void;
    fn push_frame(mux: *mut c_void, track: c_int, data: *const u8, size: usize, pts: i64) -> c_int;
    fn finish_mux(mux: *mut c_void) -> c_int;
    fn free_mux(mux: *mut c_void);
}
struct Mux(NonNull<c_void>);
impl Drop for Mux {
    fn drop(&mut self) {
        // Sole owner of the opaque handle, including on early read errors.
        unsafe { free_mux(self.0.as_ptr()) }
    }
}
impl Mux {
    fn push(&self, track: i32, buf: &[u8], pts: i64) -> io::Result<()> {
        // The bridge validates the length and copies before returning.
        let rc = unsafe { push_frame(self.0.as_ptr(), track, buf.as_ptr(), buf.len(), pts) };
        if rc < 0 {
            return Err(io::Error::other(format!("track {track}: {rc}")));
        }
        Ok(())
    }
}
fn main() -> io::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("--ready") => return Ok(()),
        Some(_) => return Err(io::Error::other("unexpected argument")),
        None => {}
    }
    let mut video = File::open("video.yuv")?;
    let mut audio = [File::open("cat.f32")?, File::open("spa.f32")?];
    let output = File::create_new("partial.mp4")?;
    // The fd stays live through trailer writing. C opens a separate descriptor.
    let mux = Mux(NonNull::new(unsafe { open_mux(output.as_raw_fd()) })
        .ok_or_else(|| io::Error::other("init mux"))?);
    let mut yuv = vec![0; 640 * 360 * 3 / 2];
    let mut pcm = [0; 1024 * 2 * 4];
    let mut sample = 0;
    for frame in 0..200 {
        video.read_exact(&mut yuv)?;
        mux.push(0, &yuv, frame)?;
        while sample * 25 < (frame + 1) * 48000 {
            for (i, input) in audio.iter_mut().enumerate() {
                input.read_exact(&mut pcm)?;
                mux.push(i as i32 + 1, &pcm, sample)?;
            }
            sample += 1024;
        }
        if (frame + 1) % 10 == 0 {
            println!("frame={}\nprogress=continue", frame + 1);
        }
    }
    if unsafe { finish_mux(mux.0.as_ptr()) } < 0 {
        return Err(io::Error::other("flush mux"));
    }
    println!("progress=end");
    Ok(())
}
