//! Dedicated bounded decoder/mixer/output worker. Data's Rc index stays on UI;
//! independently owned file slices/decoders cross the command queue safely.
use super::{Decoder, Loop, Mixer, Snapshot, FRAMES};
use crate::pak::Data;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::Duration,
};
pub trait Output: Send {
    fn write(&mut self, pcm: &[i16]) -> Result<(), String>;
}
enum Command {
    Play(Loop, String, Decoder, u32),
    Stop(Loop, u32),
    Effect(Decoder),
    Control(i32, f64),
    Seek(Loop, f64),
    PauseAmbient(bool),
    Focus(bool),
    Restore(
        Option<(String, Decoder)>,
        Option<(String, Decoder)>,
        Option<f64>,
        Option<f64>,
    ),
}
struct Request {
    command: Command,
    reply: SyncSender<Result<(), String>>,
}
#[derive(Default)]
struct Shared {
    snapshot: Snapshot,
    error: Option<String>,
}
pub struct Audio {
    data: Data,
    send: SyncSender<Request>,
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
impl Audio {
    pub fn start(
        data: Data,
        open: impl FnOnce() -> Result<Box<dyn Output>, String> + Send + 'static,
    ) -> Result<Self, String> {
        let (send, receive) = mpsc::sync_channel(8);
        let (ready_send, ready_receive) = mpsc::sync_channel(1);
        let shared = Arc::new(Mutex::new(Shared::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (state, done) = (shared.clone(), stop.clone());
        let thread = thread::Builder::new()
            .name("bg-native-audio".into())
            .stack_size(512 * 1024)
            .spawn(move || {
                let result = (|| {
                    let output = open()?;
                    let _ = ready_send.send(Ok(()));
                    run(output, receive, &state, &done)
                })();
                if let Err(error) = result {
                    if let Ok(mut state) = state.lock() {
                        state.error = Some(error.clone());
                    }
                    let _ = ready_send.send(Err(error));
                }
            })
            .map_err(|e| format!("Create audio worker: {e}"))?;
        match ready_receive.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => Ok(Self {
                data,
                send,
                shared,
                stop,
                thread: Some(thread),
            }),
            result => {
                stop.store(true, Ordering::Release);
                let _ = thread.join();
                Err(match result {
                    Ok(Err(e)) => e,
                    _ => "Native audio startup timed out/disconnected".into(),
                })
            }
        }
    }
    pub fn check_error(&self) -> Result<(), String> {
        let state = self
            .shared
            .lock()
            .map_err(|_| "Audio status poisoned".to_owned())?;
        if let Some(error) = &state.error {
            return Err(error.clone());
        }
        if self
            .thread
            .as_ref()
            .is_some_and(|thread| thread.is_finished())
        {
            return Err("Native audio worker stopped unexpectedly".into());
        }
        Ok(())
    }
    pub fn snapshot(&self) -> Result<Snapshot, String> {
        self.check_error()?;
        let state = self.shared.lock().map_err(|_| "Audio status poisoned")?;
        if let Some(error) = &state.error {
            return Err(error.clone());
        }
        Ok(state.snapshot.clone())
    }
    fn request(&mut self, command: Command) -> Result<(), String> {
        self.check_error()?;
        if self.thread.is_none() {
            return Err("Native audio is stopped".into());
        }
        let (reply, receive) = mpsc::sync_channel(1);
        self.send
            .try_send(Request { command, reply })
            .map_err(|_| "Native audio command queue full/disconnected")?;
        match receive.recv_timeout(Duration::from_secs(3)) {
            Ok(result) => result,
            Err(_) => {
                let error = "Native audio command timeout/disconnected".to_owned();
                self.stop.store(true, Ordering::Release);
                if let Ok(mut state) = self.shared.lock() {
                    state.error.get_or_insert(error.clone());
                }
                Err(error)
            }
        }
    }
    fn prepared(&self, path: &str) -> Result<Option<(String, Decoder)>, String> {
        if path.is_empty() {
            Ok(None)
        } else {
            Ok(Some((path.into(), Decoder::open(&self.data, path)?)))
        }
    }
    pub fn music(&mut self, path: &str, fade: i32) -> Result<(), String> {
        if !(0..=86400000).contains(&fade) {
            return Err("Invalid music fade".into());
        }
        self.check_error()?;
        if self.snapshot()?.music.path.as_deref() == Some(path) {
            return Ok(());
        }
        match self.prepared(path)? {
            Some((path, decoder)) => {
                self.request(Command::Play(Loop::Music, path, decoder, fade as u32))
            }
            None => self.request(Command::Stop(Loop::Music, fade as u32)),
        }
    }
    pub fn ambient(&mut self, path: &str, fade: u32) -> Result<(), String> {
        if fade > 86400000 {
            return Err("Invalid ambient fade".into());
        }
        self.check_error()?;
        if self.snapshot()?.ambient.path.as_deref() == Some(path) {
            return Ok(());
        }
        match self.prepared(path)? {
            Some((path, decoder)) => {
                self.request(Command::Play(Loop::Ambient, path, decoder, fade))
            }
            None => self.request(Command::Stop(Loop::Ambient, fade)),
        }
    }
    pub fn effect(&mut self, path: &str) -> Result<(), String> {
        self.check_error()?;
        self.request(Command::Effect(Decoder::open(&self.data, path)?))
    }
    pub fn control(&mut self, code: i32, value: f64) -> Result<(), String> {
        self.request(Command::Control(code, value))
    }
    pub fn focus(&mut self, resume: bool) -> Result<(), String> {
        self.request(Command::Focus(resume))
    }
    pub fn pause_ambient(&mut self, pause: bool) -> Result<(), String> {
        self.request(Command::PauseAmbient(pause))
    }
    pub fn seek_music(&mut self, pos: f64) -> Result<(), String> {
        self.request(Command::Seek(Loop::Music, pos))
    }
    pub fn seek_ambient(&mut self, pos: f64) -> Result<(), String> {
        self.request(Command::Seek(Loop::Ambient, pos))
    }
    pub fn restore(
        &mut self,
        music: &str,
        ambient: &str,
        mp: Option<f64>,
        ap: Option<f64>,
    ) -> Result<(), String> {
        self.check_error()?;
        let (m, a) = (self.prepared(music)?, self.prepared(ambient)?);
        self.request(Command::Restore(m, a, mp, ap))
    }
    pub fn stop(&mut self) -> Result<(), String> {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            thread.join().map_err(|_| "Native audio worker panicked")?;
        }
        self.check_error()
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
fn apply(mixer: &mut Mixer, command: Command) -> Result<(), String> {
    match command {
        Command::Play(kind, path, decoder, fade) => mixer.play_loop(kind, path, decoder, fade),
        Command::Stop(kind, fade) => mixer.stop_loop(kind, fade),
        Command::Effect(decoder) => mixer.effect(decoder),
        Command::Control(code, value) => mixer.control(code, value),
        Command::Seek(kind, pos) => mixer.seek(kind, pos),
        Command::PauseAmbient(pause) => {
            mixer.pause_ambient(pause);
            Ok(())
        }
        Command::Focus(resume) => {
            mixer.focus(resume);
            Ok(())
        }
        Command::Restore(music, ambient, mp, ap) => {
            // Build both replacement voices and seek them before altering either existing
            // loop. An error cannot leave half of a restored session installed.
            mixer.restore(music, ambient, mp, ap)
        }
    }
}
#[repr(C, align(64))]
struct OutputBlock([i16; FRAMES * 2]);
fn run(
    mut output: Box<dyn Output>,
    receive: Receiver<Request>,
    shared: &Mutex<Shared>,
    stop: &AtomicBool,
) -> Result<(), String> {
    let mut mixer = Mixer::default();
    let mut pcm = OutputBlock([0i16; FRAMES * 2]);
    while !stop.load(Ordering::Acquire) {
        for _ in 0..8 {
            match receive.try_recv() {
                Ok(request) => {
                    let result = apply(&mut mixer, request.command);
                    shared.lock().map_err(|_| "Audio status poisoned")?.snapshot = mixer.snapshot();
                    let _ = request.reply.send(result);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ok(()),
            }
        }
        mixer.render(&mut pcm.0)?;
        output.write(&pcm.0)?;
        shared.lock().map_err(|_| "Audio status poisoned")?.snapshot = mixer.snapshot();
    }
    Ok(())
}
