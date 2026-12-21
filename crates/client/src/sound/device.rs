use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, Error, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig};

use crate::sound::desk::{Line, Outlet};
use crate::sound::mixer::{Bank, Mixer};

/// The machine's default output. This is the only place that touches an audio
/// device, and only the windowed client reaches it.
pub(crate) struct Speakers {
    #[cfg(target_os = "linux")]
    _complaints: Option<std::rc::Rc<std::cell::RefCell<alsa::Output>>>,
}

impl Speakers {
    /// On Linux the sound library writes to stderr when a machine has no
    /// sound card; this catches what it says on the calling thread.
    pub(crate) fn new() -> Self {
        Self {
            #[cfg(target_os = "linux")]
            _complaints: alsa::Output::local_error_handler().ok(),
        }
    }
}

impl Outlet for Speakers {
    fn open(&mut self, bank: &Arc<Bank>) -> Option<Line> {
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?;
        let open = match config.sample_format() {
            SampleFormat::F32 => start::<f32>,
            SampleFormat::F64 => start::<f64>,
            SampleFormat::I8 => start::<i8>,
            SampleFormat::I16 => start::<i16>,
            SampleFormat::I24 => start::<cpal::I24>,
            SampleFormat::I32 => start::<i32>,
            SampleFormat::U8 => start::<u8>,
            SampleFormat::U16 => start::<u16>,
            SampleFormat::U32 => start::<u32>,
            _ => return None,
        };
        open(&device, config.into(), bank).ok()
    }
}

fn start<T: SizedSample + FromSample<f32>>(
    device: &Device,
    config: StreamConfig,
    bank: &Arc<Bank>,
) -> Result<Line, Error> {
    let (feed, orders) = channel();
    let mut mixer = Mixer::new(bank.clone(), orders, config.sample_rate);
    let channels = usize::from(config.channels).max(1);
    let lost = Arc::new(AtomicBool::new(false));
    let gone = lost.clone();
    let stream = device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            mixer.listen();
            for speakers in data.chunks_mut(channels) {
                let [left, right] = mixer.frame();
                match speakers {
                    [only] => *only = T::from_sample((left + right) * 0.5),
                    [first, second, rest @ ..] => {
                        *first = T::from_sample(left);
                        *second = T::from_sample(right);
                        rest.fill(T::EQUILIBRIUM);
                    }
                    [] => {}
                }
            }
        },
        move |error: Error| {
            if !carries_on(error.kind()) {
                gone.store(true, Ordering::Relaxed);
            }
        },
        None,
    )?;
    stream.play()?;
    Ok(Line {
        feed,
        lost,
        _stream: Box::new(stream),
    })
}

/// Hiccups the stream survives on its own; anything else means open it anew.
fn carries_on(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::Xrun | ErrorKind::DeviceChanged | ErrorKind::RealtimeDenied
    )
}
