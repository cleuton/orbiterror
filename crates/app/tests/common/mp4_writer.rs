//! Builds tiny MP4 files in memory, box by box, for the tests of the reader
//! and of the film. No tool and no film from outside is needed.

#![allow(dead_code)]

/// A small picture made once and kept with the tests: 64 by 36 pixels.
pub const FRAME: &[u8] = include_bytes!("../data/frame.jpg");

pub fn mp4_box(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = (body.len() as u32 + 8).to_be_bytes().to_vec();
    out.extend_from_slice(name);
    out.extend_from_slice(body);
    out
}

/// The same box with its size written in eight bytes.
pub fn large_box(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = 1u32.to_be_bytes().to_vec();
    out.extend_from_slice(name);
    out.extend_from_slice(&(body.len() as u64 + 16).to_be_bytes());
    out.extend_from_slice(body);
    out
}

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

/// An `esds` box that names one object type.
pub fn esds(object_type: u8) -> Vec<u8> {
    let mut config = vec![object_type, 0x15];
    config.extend_from_slice(&[0; 11]);
    let mut stream = vec![0, 1, 0, 4, config.len() as u8];
    stream.extend(config);
    let mut body = vec![0, 0, 0, 0, 3, 0x80, 0x80, 0x80, stream.len() as u8];
    body.extend(stream);
    mp4_box(b"esds", &body)
}

pub fn picture_entry(name: &[u8; 4], width: u16, height: u16, children: &[u8]) -> Vec<u8> {
    let mut body = vec![0; 78];
    body[7] = 1;
    body[24..26].copy_from_slice(&width.to_be_bytes());
    body[26..28].copy_from_slice(&height.to_be_bytes());
    body.extend_from_slice(children);
    mp4_box(name, &body)
}

pub fn sound_entry(name: &[u8; 4], rate: u32, channels: u16, children: &[u8]) -> Vec<u8> {
    let mut body = vec![0; 28];
    body[7] = 1;
    body[16..18].copy_from_slice(&channels.to_be_bytes());
    body[24..28].copy_from_slice(&(rate << 16).to_be_bytes());
    body.extend_from_slice(children);
    mp4_box(name, &body)
}

#[derive(Clone)]
pub struct Track {
    pub handler: [u8; 4],
    pub entry: Vec<u8>,
    pub timescale: u32,
    /// Ticks that each sample lasts.
    pub durations: Vec<u32>,
    pub samples: Vec<Vec<u8>>,
    /// How many samples each chunk holds.
    pub chunks: Vec<u32>,
    pub one_size: bool,
    pub co64: bool,
    /// Rows of the edit list: duration, start, speed.
    pub edits: Option<Vec<(u32, i32, u32)>>,
}

impl Track {
    fn new(
        handler: &[u8; 4],
        entry: Vec<u8>,
        timescale: u32,
        ticks: u32,
        samples: Vec<Vec<u8>>,
    ) -> Self {
        Self {
            handler: *handler,
            entry,
            timescale,
            durations: vec![ticks; samples.len()],
            chunks: vec![1; samples.len()],
            samples,
            one_size: false,
            co64: false,
            edits: None,
        }
    }

    /// Motion JPEG as `ffmpeg` writes it: `mp4v` with the type of JPEG.
    pub fn video(frames: Vec<Vec<u8>>) -> Self {
        let entry = picture_entry(b"mp4v", 64, 36, &esds(0x6C));
        Self::new(b"vide", entry, 12_288, 512, frames)
    }

    /// MP3 at 48 kHz, 1152 samples to a frame.
    pub fn sound(frames: Vec<Vec<u8>>) -> Self {
        let entry = sound_entry(b"mp4a", 48_000, 2, &esds(0x6B));
        Self::new(b"soun", entry, 48_000, 1152, frames)
    }

    fn trak(&self, offsets: &[u64]) -> Vec<u8> {
        let mut stsd = words(&[0, 1]);
        stsd.extend_from_slice(&self.entry);

        let mut stts = words(&[0, self.durations.len() as u32]);
        stts.extend(self.durations.iter().flat_map(|&d| words(&[1, d])));

        // A new row only where the number of samples changes.
        let mut runs: Vec<[u32; 3]> = Vec::new();
        for (i, &count) in self.chunks.iter().enumerate() {
            if runs.last().is_none_or(|run| run[1] != count) {
                runs.push([i as u32 + 1, count, 1]);
            }
        }
        let mut stsc = words(&[0, runs.len() as u32]);
        stsc.extend(runs.iter().flat_map(|run| words(run)));

        let count = self.samples.len() as u32;
        let stsz = if self.one_size {
            words(&[0, self.samples[0].len() as u32, count])
        } else {
            let mut stsz = words(&[0, 0, count]);
            stsz.extend(self.samples.iter().flat_map(|s| words(&[s.len() as u32])));
            stsz
        };

        let mut table = words(&[0, offsets.len() as u32]);
        for &offset in offsets {
            if self.co64 {
                table.extend(offset.to_be_bytes());
            } else {
                table.extend((offset as u32).to_be_bytes());
            }
        }
        let offsets_name: &[u8; 4] = if self.co64 { b"co64" } else { b"stco" };

        let stbl = [
            mp4_box(b"stsd", &stsd),
            mp4_box(b"stts", &stts),
            mp4_box(b"stsc", &stsc),
            mp4_box(b"stsz", &stsz),
            mp4_box(offsets_name, &table),
        ]
        .concat();
        let total: u32 = self.durations.iter().sum();
        let mut handler = words(&[0, 0]);
        handler.extend(self.handler);
        handler.extend([0; 13]);
        let mdia = [
            mp4_box(b"mdhd", &words(&[0, 0, 0, self.timescale, total, 0])),
            mp4_box(b"hdlr", &handler),
            mp4_box(b"minf", &mp4_box(b"stbl", &stbl)),
        ]
        .concat();

        let mut trak = mp4_box(b"tkhd", &[0; 84]);
        if let Some(edits) = &self.edits {
            let mut elst = words(&[0, edits.len() as u32]);
            for &(duration, start, speed) in edits {
                elst.extend(words(&[duration, start as u32, speed]));
            }
            trak.extend(mp4_box(b"edts", &mp4_box(b"elst", &elst)));
        }
        trak.extend(mp4_box(b"mdia", &mdia));
        mp4_box(b"trak", &trak)
    }
}

/// A whole file: `ftyp`, a box nobody knows, the samples and the index.
pub fn write(tracks: &[Track], large: bool) -> Vec<u8> {
    let mut file = mp4_box(b"ftyp", b"isom\0\0\x02\0isommp41");
    file.extend(mp4_box(b"wide", b"nothing to see"));

    // Where each chunk of each track will fall.
    let header = if large { 16 } else { 8 };
    let mut data = Vec::new();
    let mut offsets = Vec::new();
    for track in tracks {
        let mut samples = track.samples.iter();
        let mut of_track = Vec::new();
        for &count in &track.chunks {
            of_track.push((file.len() + header + data.len()) as u64);
            for sample in samples.by_ref().take(count as usize) {
                data.extend_from_slice(sample);
            }
        }
        offsets.push(of_track);
    }
    file.extend(if large {
        large_box(b"mdat", &data)
    } else {
        mp4_box(b"mdat", &data)
    });

    // Duration of the longest track, in thousandths.
    let longest = tracks
        .iter()
        .map(|t| u64::from(t.durations.iter().sum::<u32>()) * 1000 / u64::from(t.timescale))
        .max()
        .unwrap_or(0);
    let mut moov = mp4_box(b"mvhd", &words(&[0, 0, 0, 1000, longest as u32]));
    for (track, offsets) in tracks.iter().zip(&offsets) {
        moov.extend(track.trak(offsets));
    }
    file.extend(mp4_box(b"moov", &moov));
    file
}

/// The first `count` sound frames of the background music, after the frame
/// that only describes the file. Each is an MP3 frame with its own header.
pub fn mp3_frames(skip: usize, count: usize) -> Vec<Vec<u8>> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/music/station-x.mp3"
    );
    let file = std::fs::read(path).unwrap();
    let mut at = 0;
    if file.starts_with(b"ID3") {
        let size = file[6..10]
            .iter()
            .fold(0, |n, &b| (n << 7) | usize::from(b));
        at = 10 + size;
    }
    // Bit rates of MPEG 1 layer III, in thousands.
    const RATES: [usize; 15] = [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    let mut frames = Vec::new();
    while frames.len() < skip + count {
        assert_eq!(file[at], 0xFF, "not a frame header at {at}");
        let bits = RATES[usize::from(file[at + 2] >> 4)] * 1000;
        let padding = usize::from((file[at + 2] >> 1) & 1);
        let length = 144 * bits / 48_000 + padding;
        frames.push(file[at..at + length].to_vec());
        at += length;
    }
    frames.split_off(skip)
}

/// A film of `pictures` frames at 24 a second and `sounds` MP3 frames.
pub fn film(pictures: usize, sounds: usize) -> Vec<u8> {
    let video = Track::video(vec![FRAME.to_vec(); pictures]);
    if sounds == 0 {
        return write(&[video], false);
    }
    // From a loud stretch of the music.
    let sound = Track::sound(mp3_frames(1000, sounds));
    write(&[video, sound], false)
}
