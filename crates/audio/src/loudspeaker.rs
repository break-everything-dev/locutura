//! The sound card.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, StreamConfig, SupportedStreamConfig,
};
use crossbeam_channel::Sender;
use thiserror::Error;
use tracing::warn;

use crate::feed::Feed;
use crate::mixer::{Mixer, Sounding, mixer};

/// The sound card is asked to take this many pieces a second, so a change is heard after a hundredth of
/// a second or two. Smaller ones would wake the processor more often than an ear can tell.
const PIECES_A_SECOND: u32 = 100;
/// The longest piece that the mixer is asked for at once, whatever the sound card wants.
const LONGEST: usize = 4_096;

/// Why nothing can be heard.
#[derive(Debug, Error)]
pub enum AudioError {
    /// There is no device.
    #[error(
        "There is no loudspeaker or headphone to play on. Connect one, or check the sound settings of your system."
    )]
    NoDevice,
    /// The device that is set is not there.
    #[error("“{0}” is not connected. Connect it or choose another device in the settings.")]
    NotConnected(String),
    /// The system refused.
    #[error("The sound card does not play: {0}")]
    Refused(#[from] cpal::Error),
    /// A card with a format that nobody has met yet.
    #[error("The sound card wants a format that Locutura does not know: {0}")]
    Format(String),
}

/// An open sound card. Closed when dropped.
pub struct Loudspeaker {
    stream: cpal::Stream,
    feed: Feed,
    broken: Arc<AtomicBool>,
}

/// The names of all devices that can play.
pub fn devices() -> Result<Vec<String>, AudioError> {
    let mut names: Vec<String> =
        cpal::default_host().output_devices()?.filter_map(|device| name(&device)).collect();
    names.sort();
    names.dedup();
    Ok(names)
}

impl Loudspeaker {
    /// Opens the device of that name, or the one that the system uses. What is heard is reported to `news`.
    pub fn open(device: Option<&str>, news: Sender<Sounding>) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = match device {
            None => host.default_output_device().ok_or(AudioError::NoDevice)?,
            Some(wanted) => host
                .output_devices()?
                .find(|device| name(device).as_deref() == Some(wanted))
                .ok_or_else(|| AudioError::NotConnected(wanted.to_owned()))?,
        };
        let format = device.default_output_config()?;
        let (feed, mixer) = mixer(format.sample_rate(), news);
        let broken = Arc::new(AtomicBool::new(false));
        let stream = match format.sample_format() {
            SampleFormat::F32 => connect::<f32>(&device, &format, mixer, &broken),
            SampleFormat::I16 => connect::<i16>(&device, &format, mixer, &broken),
            SampleFormat::I32 => connect::<i32>(&device, &format, mixer, &broken),
            SampleFormat::U8 => connect::<u8>(&device, &format, mixer, &broken),
            other => Err(AudioError::Format(other.to_string())),
        }?;
        stream.play()?;
        Ok(Self { stream, feed, broken })
    }

    /// Where the sound goes in.
    pub fn feed(&self) -> &Feed {
        &self.feed
    }

    /// Whether the device has gone, for instance because headphones were unplugged. Open another one.
    pub fn is_broken(&self) -> bool {
        self.broken.load(Relaxed)
    }

    /// Lets the sound card sleep while there is nothing to say for a longer time.
    pub fn rest(&self) -> Result<(), AudioError> {
        Ok(self.stream.pause()?)
    }

    /// Wakes it up again. Costs a few hundredths of a second, so do it when a line begins to appear.
    pub fn wake(&self) -> Result<(), AudioError> {
        Ok(self.stream.play()?)
    }
}

fn name(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|description| description.name().to_owned())
}

fn connect<T: SizedSample + FromSample<f32> + Send + 'static>(
    device: &cpal::Device,
    format: &SupportedStreamConfig,
    mixer: Mixer,
    broken: &Arc<AtomicBool>,
) -> Result<cpal::Stream, AudioError> {
    let mut config: StreamConfig = format.config();
    let channels = usize::from(config.channels);
    let wanted = config.sample_rate / PIECES_A_SECOND;
    if let cpal::SupportedBufferSize::Range { min, max } = format.buffer_size() {
        config.buffer_size = BufferSize::Fixed(wanted.clamp(*min, *max));
    }

    let mut mixer = mixer;
    let mut mono = vec![0.0_f32; LONGEST];
    let play = move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
        for part in out.chunks_mut(LONGEST * channels) {
            let mono = &mut mono[..part.len() / channels];
            mixer.fill(mono);
            for (frame, sample) in part.chunks_mut(channels).zip(mono) {
                frame.fill(T::from_sample(*sample));
            }
        }
    };
    let broken = Arc::clone(broken);
    let trouble = move |error: cpal::Error| match error.kind() {
        ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged => {}
        _ => {
            warn!(%error, "the sound card has stopped");
            broken.store(true, Relaxed);
        }
    };
    Ok(device.build_output_stream(config, play, trouble, None)?)
}
