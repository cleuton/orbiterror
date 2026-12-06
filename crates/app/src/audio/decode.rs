//! Turns the bytes of an MP3 file into samples. It takes bytes and not a path,
//! so it works wherever the bytes come from.

use std::io::Cursor;

use symphonia::core::codecs::audio::well_known::CODEC_ID_MP3;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::TrackType;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::packet::Packet;
use symphonia::core::units::{Duration, Timestamp};

use super::music::MusicTrack;

// snippet: decode
/// Decodes the whole file. With `gapless` the silence that the encoder added
/// before and after the music is cut off, which a loop needs.
pub fn decode_mp3(bytes: Vec<u8>) -> Result<MusicTrack, String> {
    decode(bytes, true)
}

pub fn decode(bytes: Vec<u8>, gapless: bool) -> Result<MusicTrack, String> {
    let text = |e: Error| e.to_string();
    let source = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
    let mut hint = Hint::new();
    hint.with_extension("mp3");
    let mut file = symphonia::default::get_probe()
        .probe(&hint, source, Default::default(), Default::default())
        .map_err(text)?;
    let track = file
        .default_track(TrackType::Audio)
        .ok_or("the file holds no audio")?;
    let id = track.id;
    let parameters = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or("the file does not say how its audio is coded")?;
    let rate = parameters
        .sample_rate
        .ok_or("the file does not give its sample rate")?;
    let options = AudioDecoderOptions::default().gapless(gapless);
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(parameters, &options)
        .map_err(text)?;

    let mut samples = Vec::new();
    let mut buffer: Vec<i16> = Vec::new();
    while let Some(packet) = file.next_packet().map_err(text)? {
        if packet.track_id != id {
            continue;
        }
        append(decoder.as_mut(), &packet, &mut buffer, &mut samples)?;
    }
    if samples.is_empty() {
        return Err("no audio could be decoded".into());
    }
    samples.shrink_to_fit();
    Ok(MusicTrack { samples, rate })
}
// end snippet: decode

// snippet: append-packet
/// Decodes one packet and adds its sound to the end of `samples`, as left and
/// right in turn.
fn append(
    decoder: &mut dyn AudioDecoder,
    packet: &Packet,
    buffer: &mut Vec<i16>,
    samples: &mut Vec<i16>,
) -> Result<(), String> {
    let audio = match decoder.decode(packet) {
        Ok(audio) => audio,
        // One damaged packet is a tiny hole, not a reason to give up.
        Err(Error::DecodeError(_)) => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    if audio.frames() == 0 {
        return Ok(());
    }
    let channels = audio.samples_interleaved() / audio.frames();
    buffer.resize(audio.samples_interleaved(), 0);
    audio.copy_to_slice_interleaved(&mut *buffer);
    for frame in buffer.chunks_exact(channels) {
        // Mono goes to both sides.
        samples.push(frame[0]);
        samples.push(frame[1.min(channels - 1)]);
    }
    Ok(())
}
// end snippet: append-packet

// snippet: decode-packets
/// Decodes MP3 frames that came out of another container: the film keeps its
/// sound as one frame in each sample of its MP4 file.
pub fn decode_packets<'a>(
    rate: u32,
    packets: impl IntoIterator<Item = &'a [u8]>,
) -> Result<MusicTrack, String> {
    let mut parameters = AudioCodecParameters::new();
    parameters.for_codec(CODEC_ID_MP3).with_sample_rate(rate);
    let options = AudioDecoderOptions::default().gapless(false);
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(&parameters, &options)
        .map_err(|e| e.to_string())?;

    let mut samples = Vec::new();
    let mut buffer = Vec::new();
    for (i, data) in packets.into_iter().enumerate() {
        // The times are not used: the packets are already in order.
        let packet = Packet::new(0, Timestamp::new(i as i64), Duration::new(1), data);
        append(decoder.as_mut(), &packet, &mut buffer, &mut samples)?;
    }
    if samples.is_empty() {
        return Err("no audio could be decoded".into());
    }
    samples.shrink_to_fit();
    Ok(MusicTrack { samples, rate })
}
// end snippet: decode-packets
