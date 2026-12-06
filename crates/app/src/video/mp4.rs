//! A reader for the one kind of MP4 file the game plays: Motion JPEG pictures
//! and MP3 sound. It only looks at bytes it is given, opens no file and never
//! trusts a size or a position without checking it.
//!
//! An MP4 file is made of boxes, one inside another. Each starts with its size
//! and a name of four letters. The film itself is a long run of bytes in the
//! `mdat` box; the `moov` box is the index that says where each picture and
//! each piece of sound begins, how long it is and when it is due.

use std::fmt;

/// Files above this size are refused.
pub const MAX_FILE: u64 = 256 * 1024 * 1024;

/// How to make a file this reader accepts.
pub const FFMPEG_COMMAND: &str = "ffmpeg -i cutscene-original.mp4 -vf \"scale=960:-2,fps=24\" \
-c:v mjpeg -q:v 5 -pix_fmt yuvj420p -c:a libmp3lame -ar 48000 -ac 2 -b:a 160k assets/video/intro.mp4";

/// One picture, or one piece of sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Where it starts in the file, and how many bytes it takes.
    pub offset: usize,
    pub size: usize,
    /// When it is due and for how long, in seconds.
    pub time: f64,
    pub duration: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VideoTrack {
    pub width: u32,
    pub height: u32,
    pub samples: Vec<Sample>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SoundTrack {
    pub rate: u32,
    pub channels: u16,
    /// Seconds at the start of the decoded sound that are not part of it: the
    /// silence an MP3 encoder puts in front.
    pub start: f64,
    pub samples: Vec<Sample>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Movie {
    /// The length the file declares, in seconds.
    pub duration: f64,
    pub video: VideoTrack,
    pub sound: Option<SoundTrack>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mp4Error {
    TooBig,
    /// Not an MP4 file at all, or one cut short or damaged.
    Damaged(&'static str),
    Fragmented,
    NoVideo,
    TwoTracks(&'static str),
    VideoCodec(String),
    SoundCodec(String),
    EditList,
}

impl fmt::Display for Mp4Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let convert =
            |f: &mut fmt::Formatter<'_>| write!(f, "; convert it with ffmpeg: {FFMPEG_COMMAND}");
        match self {
            Self::TooBig => write!(f, "the file is larger than {} MB", MAX_FILE >> 20),
            Self::Damaged(what) => write!(f, "not a complete MP4 file: {what}"),
            Self::Fragmented => {
                write!(f, "fragmented MP4 is not read")?;
                convert(f)
            }
            Self::NoVideo => write!(f, "there is no video track"),
            Self::TwoTracks(kind) => write!(f, "there is more than one {kind} track"),
            Self::VideoCodec(name) => {
                write!(f, "video is {name}, not Motion JPEG")?;
                convert(f)
            }
            Self::SoundCodec(name) => {
                write!(f, "sound is {name}, not MP3")?;
                convert(f)
            }
            Self::EditList => {
                write!(f, "the file has an edit list that is not read")?;
                convert(f)
            }
        }
    }
}

type Result<T> = std::result::Result<T, Mp4Error>;

fn bytes<const N: usize>(data: &[u8], at: usize) -> Result<[u8; N]> {
    at.checked_add(N)
        .and_then(|end| data.get(at..end))
        .and_then(|slice| slice.try_into().ok())
        .ok_or(Mp4Error::Damaged("a box is shorter than it should be"))
}

fn u8_at(data: &[u8], at: usize) -> Result<u8> {
    bytes::<1>(data, at).map(|b| b[0])
}

fn u16_at(data: &[u8], at: usize) -> Result<u16> {
    bytes(data, at).map(u16::from_be_bytes)
}

fn u32_at(data: &[u8], at: usize) -> Result<u32> {
    bytes(data, at).map(u32::from_be_bytes)
}

fn u64_at(data: &[u8], at: usize) -> Result<u64> {
    bytes(data, at).map(u64::from_be_bytes)
}

// snippet: mp4-walk
/// A box: its four-letter name and what is inside it.
#[derive(Clone, Copy)]
struct Mp4Box<'a> {
    name: [u8; 4],
    body: &'a [u8],
}

/// The boxes that lie side by side in `data`. A size of 1 means that the real
/// size follows in eight bytes; a size of 0, that the box runs to the end.
/// Boxes nobody asks for are simply never looked into.
fn boxes(data: &[u8]) -> Result<Vec<Mp4Box<'_>>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let name = bytes(data, at + 4)?;
        let (size, header) = match u32_at(data, at)? {
            0 => ((data.len() - at) as u64, 8),
            1 => (u64_at(data, at + 8)?, 16),
            size => (u64::from(size), 8),
        };
        let left = (data.len() - at) as u64;
        if size < header || size > left {
            return Err(Mp4Error::Damaged("a box is larger than what holds it"));
        }
        let end = at + size as usize;
        found.push(Mp4Box {
            name,
            body: &data[at + header as usize..end],
        });
        at = end;
    }
    Ok(found)
}

/// The first box of that name among these.
fn find<'a>(list: &[Mp4Box<'a>], name: &[u8; 4]) -> Option<&'a [u8]> {
    list.iter().find(|b| &b.name == name).map(|b| b.body)
}

fn need<'a>(list: &[Mp4Box<'a>], name: &[u8; 4], what: &'static str) -> Result<&'a [u8]> {
    find(list, name).ok_or(Mp4Error::Damaged(what))
}
// end snippet: mp4-walk

/// Reads a whole file.
pub fn parse(file: &[u8]) -> Result<Movie> {
    if file.len() as u64 > MAX_FILE {
        return Err(Mp4Error::TooBig);
    }
    let top = boxes(file)?;
    if find(&top, b"moof").is_some() {
        return Err(Mp4Error::Fragmented);
    }
    let moov = boxes(need(&top, b"moov", "there is no moov box")?)?;
    if find(&moov, b"mvex").is_some() {
        return Err(Mp4Error::Fragmented);
    }
    let (timescale, duration) = header_times(need(&moov, b"mvhd", "there is no mvhd box")?)?;

    let mut video = None;
    let mut sound = None;
    for trak in moov.iter().filter(|b| &b.name == b"trak") {
        match read_track(file.len(), &boxes(trak.body)?)? {
            Some(Track::Video(track)) if video.is_none() => video = Some(track),
            Some(Track::Video(_)) => return Err(Mp4Error::TwoTracks("video")),
            Some(Track::Sound(track)) if sound.is_none() => sound = Some(track),
            Some(Track::Sound(_)) => return Err(Mp4Error::TwoTracks("sound")),
            // Text tracks and the like are none of our business.
            None => {}
        }
    }
    Ok(Movie {
        duration: duration as f64 / f64::from(timescale),
        video: video.ok_or(Mp4Error::NoVideo)?,
        sound,
    })
}

/// The timescale (ticks per second) and duration of `mvhd` or `mdhd`, which
/// start the same way. Version 1 uses eight bytes where version 0 uses four.
fn header_times(body: &[u8]) -> Result<(u32, u64)> {
    let (timescale, duration) = if u8_at(body, 0)? == 1 {
        (u32_at(body, 20)?, u64_at(body, 24)?)
    } else {
        (u32_at(body, 12)?, u64::from(u32_at(body, 16)?))
    };
    if timescale == 0 {
        return Err(Mp4Error::Damaged("a timescale of zero"));
    }
    Ok((timescale, duration))
}

enum Track {
    Video(VideoTrack),
    Sound(SoundTrack),
}

fn read_track(file_length: usize, trak: &[Mp4Box]) -> Result<Option<Track>> {
    let mdia = boxes(need(trak, b"mdia", "a track has no mdia box")?)?;
    let handler = bytes::<4>(need(&mdia, b"hdlr", "a track has no hdlr box")?, 8)?;
    if &handler != b"vide" && &handler != b"soun" {
        return Ok(None);
    }
    let (timescale, _) = header_times(need(&mdia, b"mdhd", "a track has no mdhd box")?)?;
    let minf = boxes(need(&mdia, b"minf", "a track has no minf box")?)?;
    let stbl = boxes(need(&minf, b"stbl", "a track has no sample table")?)?;
    let entry = sample_entry(need(&stbl, b"stsd", "a track has no stsd box")?)?;
    let start = edit_start(trak, timescale)?;
    let samples = read_samples(file_length, &stbl, timescale, start)?;

    if &handler == b"vide" {
        video_codec(&entry)?;
        let width = u32::from(u16_at(entry.body, 24)?);
        let height = u32::from(u16_at(entry.body, 26)?);
        Ok(Some(Track::Video(VideoTrack {
            width,
            height,
            samples,
        })))
    } else {
        sound_codec(&entry)?;
        Ok(Some(Track::Sound(SoundTrack {
            channels: u16_at(entry.body, 16)?,
            // A number with sixteen bits after the point.
            rate: u32_at(entry.body, 24)? >> 16,
            start,
            samples,
        })))
    }
}

/// The first description in `stsd`: its name says how the samples are coded.
fn sample_entry(stsd: &[u8]) -> Result<Mp4Box<'_>> {
    // Four bytes of version and flags, four of how many entries follow.
    boxes(stsd.get(8..).unwrap_or_default())?
        .into_iter()
        .next()
        .ok_or(Mp4Error::Damaged("stsd describes nothing"))
}

// snippet: mp4-codecs
/// The number that `esds` gives for the kind of coding. It sits inside two
/// nested descriptors, each a tag, a length and its contents.
fn object_type(children: &[u8]) -> Result<u8> {
    let esds = need(&boxes(children)?, b"esds", "there is no esds box")?;
    // The length takes up to four bytes, seven bits in each; the high bit says
    // that another follows. Returns where the contents start.
    let open = |at: usize, tag: u8| -> Result<usize> {
        if u8_at(esds, at)? != tag {
            return Err(Mp4Error::Damaged("esds is not as expected"));
        }
        let mut next = at + 1;
        for _ in 0..4 {
            next += 1;
            if u8_at(esds, next - 1)? & 0x80 == 0 {
                break;
            }
        }
        Ok(next)
    };
    // Version and flags, then the stream descriptor: a number and its flags.
    let stream = open(4, 3)?;
    let flags = u8_at(esds, stream + 2)?;
    let mut at = stream + 3;
    if flags & 0x80 != 0 {
        at += 2;
    }
    if flags & 0x40 != 0 {
        at += 1 + usize::from(u8_at(esds, at)?);
    }
    if flags & 0x20 != 0 {
        at += 2;
    }
    // The decoder descriptor starts with the number we want.
    u8_at(esds, open(at, 4)?)
}

fn name_of(entry: &Mp4Box) -> String {
    let name = String::from_utf8_lossy(&entry.name).into_owned();
    match &entry.name {
        b"avc1" | b"avc3" => format!("H.264 ({name})"),
        b"hvc1" | b"hev1" => format!("H.265 ({name})"),
        b"vp09" => format!("VP9 ({name})"),
        b"av01" => format!("AV1 ({name})"),
        _ => name,
    }
}

/// Motion JPEG is `jpeg`, or `mp4v` with the object type of JPEG.
fn video_codec(entry: &Mp4Box) -> Result<()> {
    // A picture description is 78 bytes long before its own boxes.
    let children = entry.body.get(78..).unwrap_or_default();
    match &entry.name {
        b"jpeg" => Ok(()),
        b"mp4v" if object_type(children)? == 0x6C => Ok(()),
        _ => Err(Mp4Error::VideoCodec(name_of(entry))),
    }
}

/// MP3 is `.mp3`, or `mp4a` with the object type of MP3.
fn sound_codec(entry: &Mp4Box) -> Result<()> {
    // 28 bytes of description; the QuickTime kind of version 1 adds 16.
    let extra = if u16_at(entry.body, 8)? == 1 { 16 } else { 0 };
    let children = entry.body.get(28 + extra..).unwrap_or_default();
    match &entry.name {
        b".mp3" => Ok(()),
        b"mp4a" => match object_type(children)? {
            0x6B => Ok(()),
            0x40 => Err(Mp4Error::SoundCodec("AAC (mp4a)".into())),
            other => Err(Mp4Error::SoundCodec(format!("mp4a of type {other:#04x}"))),
        },
        _ => Err(Mp4Error::SoundCodec(name_of(entry))),
    }
}
// end snippet: mp4-codecs

// snippet: mp4-edit-list
/// The edit list says which part of a track to play. Only the plain case is
/// read: one stretch at normal speed, starting less than a second in. That is
/// what `ffmpeg` writes to skip the silence the MP3 encoder adds.
fn edit_start(trak: &[Mp4Box], timescale: u32) -> Result<f64> {
    let Some(edts) = find(trak, b"edts") else {
        return Ok(0.0);
    };
    let Some(elst) = find(&boxes(edts)?, b"elst") else {
        return Ok(0.0);
    };
    match u32_at(elst, 4)? {
        0 => return Ok(0.0),
        1 => {}
        _ => return Err(Mp4Error::EditList),
    }
    // Duration, then where in the track to start, then the speed.
    let (start, rate_at) = if u8_at(elst, 0)? == 1 {
        (u64_at(elst, 16)? as i64, 24)
    } else {
        (i64::from(u32_at(elst, 12)? as i32), 16)
    };
    let seconds = start as f64 / f64::from(timescale);
    if u32_at(elst, rate_at)? != 0x0001_0000 || !(0.0..1.0).contains(&seconds) {
        return Err(Mp4Error::EditList);
    }
    Ok(seconds)
}
// end snippet: mp4-edit-list

// snippet: mp4-sample-tables
/// A table after its version, flags and number of rows, checked to hold that
/// many rows of `row` bytes. Nothing is reserved for rows that are not there.
fn table(body: &[u8], header: usize, row: usize) -> Result<(usize, &[u8])> {
    let count = u32_at(body, header - 4)? as usize;
    let rows = body.get(header..).unwrap_or_default();
    match count.checked_mul(row) {
        Some(length) if length <= rows.len() => Ok((count, rows)),
        _ => Err(Mp4Error::Damaged("a table is shorter than it says")),
    }
}

/// `stsz`: the size of each sample, or one size for all of them.
fn sample_sizes(stbl: &[Mp4Box], file_length: usize) -> Result<Vec<usize>> {
    let stsz = need(stbl, b"stsz", "there is no stsz box")?;
    let same = u32_at(stsz, 4)? as usize;
    let count = u32_at(stsz, 8)? as usize;
    // No file holds more samples than it has bytes.
    if count > file_length {
        return Err(Mp4Error::Damaged("more samples than bytes"));
    }
    if same != 0 {
        return Ok(vec![same; count]);
    }
    let (count, rows) = table(stsz, 12, 4)?;
    (0..count)
        .map(|i| u32_at(rows, i * 4).map(|size| size as usize))
        .collect()
}

/// `stts`: runs of samples that last the same number of ticks.
fn sample_durations(stbl: &[Mp4Box], samples: usize) -> Result<Vec<u32>> {
    let stts = need(stbl, b"stts", "there is no stts box")?;
    let (runs, rows) = table(stts, 8, 8)?;
    let mut durations = Vec::with_capacity(samples);
    for run in 0..runs {
        let count = u32_at(rows, run * 8)? as usize;
        let ticks = u32_at(rows, run * 8 + 4)?;
        if count > samples - durations.len() {
            return Err(Mp4Error::Damaged("stts times more samples than exist"));
        }
        durations.resize(durations.len() + count, ticks);
    }
    if durations.len() != samples {
        return Err(Mp4Error::Damaged("stts leaves samples without a time"));
    }
    Ok(durations)
}

/// `stco` or `co64`: where each chunk starts in the file, in four bytes or,
/// for large files, eight.
fn chunk_offsets(stbl: &[Mp4Box]) -> Result<Vec<u64>> {
    if let Some(stco) = find(stbl, b"stco") {
        let (count, rows) = table(stco, 8, 4)?;
        return (0..count)
            .map(|i| u32_at(rows, i * 4).map(u64::from))
            .collect();
    }
    let co64 = need(stbl, b"co64", "there is no table of chunk offsets")?;
    let (count, rows) = table(co64, 8, 8)?;
    (0..count).map(|i| u64_at(rows, i * 8)).collect()
}
// end snippet: mp4-sample-tables

// snippet: mp4-sample-ranges
/// Samples are stored in chunks, one after another. `stsc` says how many each
/// chunk holds, in runs: "from chunk 1, five samples each; from chunk 9,
/// two". Walking the chunks and adding up sizes gives where every sample is.
fn read_samples(
    file_length: usize,
    stbl: &[Mp4Box],
    timescale: u32,
    start: f64,
) -> Result<Vec<Sample>> {
    let sizes = sample_sizes(stbl, file_length)?;
    let durations = sample_durations(stbl, sizes.len())?;
    let offsets = chunk_offsets(stbl)?;
    let stsc = need(stbl, b"stsc", "there is no stsc box")?;
    let (runs, rows) = table(stsc, 8, 12)?;

    let mut samples = Vec::with_capacity(sizes.len());
    let mut run = 0;
    let mut per_chunk = 0;
    let mut ticks: u64 = 0;
    let seconds = |ticks: u64| ticks as f64 / f64::from(timescale);
    for (chunk, &offset) in offsets.iter().enumerate() {
        // Chunks are counted from one.
        while run < runs && u32_at(rows, run * 12)? as usize <= chunk + 1 {
            per_chunk = u32_at(rows, run * 12 + 4)?;
            run += 1;
        }
        let mut at = offset;
        for _ in 0..per_chunk {
            let i = samples.len();
            let Some(&size) = sizes.get(i) else {
                break;
            };
            let end = at.checked_add(size as u64);
            if end.is_none_or(|end| end > file_length as u64) {
                return Err(Mp4Error::Damaged("a sample ends past the file"));
            }
            samples.push(Sample {
                offset: at as usize,
                size,
                time: seconds(ticks) - start,
                duration: seconds(u64::from(durations[i])),
            });
            ticks += u64::from(durations[i]);
            at += size as u64;
        }
    }
    if samples.len() != sizes.len() {
        return Err(Mp4Error::Damaged("the chunks do not hold every sample"));
    }
    Ok(samples)
}
// end snippet: mp4-sample-ranges
