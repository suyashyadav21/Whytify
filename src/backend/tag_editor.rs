//! Safe local audio tag editor (MP3, M4A, FLAC only): edits title, artist, album, year, track
//! number, and cover art without touching ReplayGain or unknown frames/atoms.
//!
//! Save flow: write to `<filename>.whytify-tmp` in the same folder -> verify by re-reading tags
//! -> back up original to `<data_dir>/tag-backups` (if enabled) -> atomic replace -> clean up
//! `.whytify-tmp` on any error leaving the original file byte-identical.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

use image::imageops::FilterType;
use image::ImageFormat;
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, FileType, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::items::Timestamp;
use lofty::tag::{Accessor, Tag};

use super::local_tags;
use super::watched::{TAG_BACKUP_DIR, TAG_TEMP_SUFFIX};
use crate::model::Track;
use crate::store::library::now_ms;

pub const MAX_TAG_TEXT_LEN: usize = 256;
pub const MAX_COVER_BYTES: usize = 10 * 1024 * 1024;
pub const COVER_DOWNSCALE_MAX_PX: u32 = 1000;
pub const MAX_TAG_BACKUPS: usize = 20;
pub const MAX_TAG_BACKUP_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagEditorError {
    UnsupportedFormat(String),
    InvalidYear,
    InvalidTrackNumber,
    CoverTooLarge,
    UnsupportedCoverFormat,
    InvalidCoverImage,
    FileLocked(String),
    VerifyFailed(String),
    Io(String),
}

impl std::fmt::Display for TagEditorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedFormat(ext) => {
                write!(
                    f,
                    "Read-only format ({ext}): only MP3, M4A, and FLAC can be edited."
                )
            }
            Self::InvalidYear => write!(f, "Year must be between 1000 and 2999."),
            Self::InvalidTrackNumber => write!(f, "Track number must be between 1 and 9999."),
            Self::CoverTooLarge => write!(f, "Cover image exceeds the 10 MB limit."),
            Self::UnsupportedCoverFormat => {
                write!(f, "Only JPEG and PNG cover images are supported.")
            }
            Self::InvalidCoverImage => write!(f, "The selected cover file is not a valid image."),
            Self::FileLocked(msg) => write!(f, "File is in use or locked ({msg})."),
            Self::VerifyFailed(msg) => write!(f, "Tag verification failed ({msg})."),
            Self::Io(msg) => write!(f, "{msg}"),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EditableTags {
    pub path: PathBuf,
    pub format_label: String,
    pub writable: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: String,
    pub track_number: String,
    pub has_cover: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum CoverEdit {
    #[default]
    Keep,
    Remove,
    Set {
        bytes: Vec<u8>,
        downscale: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagEditInput {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: String,
    pub track_number: String,
    pub cover: CoverEdit,
}

/// Returns `true` for MP3, M4A, and FLAC (the only formats we write tags to).
pub fn is_writable_format(path: &Path) -> bool {
    matches!(extension_lower(path).as_str(), "mp3" | "m4a" | "flac")
}

pub fn extension_lower(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Strip control characters, trim surrounding whitespace, and cap at `MAX_TAG_TEXT_LEN` chars.
pub fn sanitize_tag_text(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(MAX_TAG_TEXT_LEN)
        .collect()
}

pub fn validate_year(raw: &str) -> Result<Option<u32>, TagEditorError> {
    let s = sanitize_tag_text(raw);
    if s.is_empty() {
        return Ok(None);
    }
    let y: u32 = s.parse().map_err(|_| TagEditorError::InvalidYear)?;
    if (1000..=2999).contains(&y) {
        Ok(Some(y))
    } else {
        Err(TagEditorError::InvalidYear)
    }
}

pub fn validate_track_number(raw: &str) -> Result<Option<u32>, TagEditorError> {
    let s = sanitize_tag_text(raw);
    if s.is_empty() {
        return Ok(None);
    }
    let n: u32 = s.parse().map_err(|_| TagEditorError::InvalidTrackNumber)?;
    if (1..=9999).contains(&n) {
        Ok(Some(n))
    } else {
        Err(TagEditorError::InvalidTrackNumber)
    }
}

/// Validate JPEG/PNG cover bytes (<= 10 MB), decode to verify integrity, and optionally downscale.
pub fn prepare_cover(bytes: &[u8], downscale: bool) -> Result<(Vec<u8>, MimeType), TagEditorError> {
    if bytes.len() > MAX_COVER_BYTES {
        return Err(TagEditorError::CoverTooLarge);
    }
    let fmt = image::guess_format(bytes).map_err(|_| TagEditorError::UnsupportedCoverFormat)?;
    let (out_fmt, mime) = match fmt {
        ImageFormat::Jpeg => (ImageFormat::Jpeg, MimeType::Jpeg),
        ImageFormat::Png => (ImageFormat::Png, MimeType::Png),
        _ => return Err(TagEditorError::UnsupportedCoverFormat),
    };
    let img = image::load_from_memory_with_format(bytes, out_fmt)
        .map_err(|_| TagEditorError::InvalidCoverImage)?;
    if !downscale
        || (img.width() <= COVER_DOWNSCALE_MAX_PX && img.height() <= COVER_DOWNSCALE_MAX_PX)
    {
        return Ok((bytes.to_vec(), mime));
    }
    let resized = img.resize(
        COVER_DOWNSCALE_MAX_PX,
        COVER_DOWNSCALE_MAX_PX,
        FilterType::Lanczos3,
    );
    let mut out = Vec::new();
    resized
        .write_to(&mut Cursor::new(&mut out), out_fmt)
        .map_err(|_| TagEditorError::InvalidCoverImage)?;
    if out.len() > MAX_COVER_BYTES {
        return Err(TagEditorError::CoverTooLarge);
    }
    Ok((out, mime))
}

fn classify_io_err(err: std::io::Error) -> TagEditorError {
    let is_lock = err.kind() == std::io::ErrorKind::PermissionDenied
        || matches!(err.raw_os_error(), Some(32 | 33 | 5));
    if is_lock {
        TagEditorError::FileLocked(err.to_string())
    } else {
        TagEditorError::Io(err.to_string())
    }
}

/// Temp path in the same folder with the `.whytify-tmp` suffix.
pub fn temp_path_for(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "audio".into());
    name.push(TAG_TEMP_SUFFIX);
    path.with_file_name(name)
}

struct TempCleanup(Option<PathBuf>);
impl Drop for TempCleanup {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Read editable tag fields for `path` (marks unsupported formats as `writable: false`).
pub fn read_editable_tags(path: &Path) -> Result<EditableTags, TagEditorError> {
    let ext = extension_lower(path);
    let writable = is_writable_format(path);
    let tagged = Probe::open(path)
        .map_err(|e| TagEditorError::Io(e.to_string()))?
        .read()
        .map_err(|e| TagEditorError::Io(e.to_string()))?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    let (title, artist, album, year, track_number, has_cover) = if let Some(t) = tag {
        (
            t.title().map(|s| s.into_owned()).unwrap_or_default(),
            t.artist().map(|s| s.into_owned()).unwrap_or_default(),
            t.album().map(|s| s.into_owned()).unwrap_or_default(),
            t.date().map(|d| d.year.to_string()).unwrap_or_default(),
            t.track().map(|n| n.to_string()).unwrap_or_default(),
            !t.pictures().is_empty(),
        )
    } else {
        Default::default()
    };
    Ok(EditableTags {
        path: path.to_path_buf(),
        format_label: ext.to_ascii_uppercase(),
        writable,
        title,
        artist,
        album,
        year,
        track_number,
        has_cover,
    })
}

fn backup_original(path: &Path, data_dir: &Path) -> Result<PathBuf, TagEditorError> {
    let dir = data_dir.join(TAG_BACKUP_DIR);
    std::fs::create_dir_all(&dir).map_err(classify_io_err)?;
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("track");
    let ext = extension_lower(path);
    let dest = dir.join(format!("{stem}_{}.{ext}", now_ms()));
    std::fs::copy(path, &dest).map_err(classify_io_err)?;
    prune_backups(&dir);
    Ok(dest)
}

/// Keep at most `MAX_TAG_BACKUPS` files and `MAX_TAG_BACKUP_BYTES` total in `tag-backups/`.
pub fn prune_backups(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = entries
        .flatten()
        .filter_map(|e| {
            let meta = e.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            let mtime = meta.modified().unwrap_or(std::time::UNIX_EPOCH);
            Some((e.path(), meta.len(), mtime))
        })
        .collect();
    // Oldest first.
    files.sort_by_key(|(_, _, t)| *t);
    let mut count = files.len();
    let mut total_bytes: u64 = files.iter().map(|(_, len, _)| *len).sum();
    for (p, len, _) in files {
        if count <= MAX_TAG_BACKUPS && total_bytes <= MAX_TAG_BACKUP_BYTES {
            break;
        }
        if std::fs::remove_file(&p).is_ok() {
            count = count.saturating_sub(1);
            total_bytes = total_bytes.saturating_sub(len);
        }
    }
}

fn replace_with_retry(tmp: &Path, dest: &Path) -> Result<(), TagEditorError> {
    for attempt in 0..4 {
        match std::fs::rename(tmp, dest) {
            Ok(()) => return Ok(()),
            Err(e) => {
                let classified = classify_io_err(e);
                if matches!(classified, TagEditorError::FileLocked(_)) && attempt < 3 {
                    std::thread::sleep(Duration::from_millis(60 * (attempt + 1) as u64));
                    continue;
                }
                return Err(classified);
            }
        }
    }
    Err(TagEditorError::FileLocked("sharing violation".into()))
}

fn probe_with_ext(
    probe_path: &Path,
    orig_path: &Path,
) -> Result<lofty::file::TaggedFile, TagEditorError> {
    let ft = match extension_lower(orig_path).as_str() {
        "mp3" => FileType::Mpeg,
        "m4a" => FileType::Mp4,
        "flac" => FileType::Flac,
        other => {
            return Err(TagEditorError::UnsupportedFormat(
                other.to_ascii_uppercase(),
            ))
        }
    };
    let file = std::fs::File::open(probe_path).map_err(classify_io_err)?;
    let reader = std::io::BufReader::new(file);
    Probe::with_file_type(reader, ft)
        .read()
        .map_err(|e| TagEditorError::Io(e.to_string()))
}

/// Safely write `input` tags to `path`, verifying before replacing and preserving unrelated tags.
pub fn save_tags_blocking(
    path: &Path,
    input: &TagEditInput,
    data_dir: &Path,
    covers_dir: &Path,
    make_backup: bool,
) -> Result<(Track, Option<PathBuf>), TagEditorError> {
    if !is_writable_format(path) {
        return Err(TagEditorError::UnsupportedFormat(
            extension_lower(path).to_ascii_uppercase(),
        ));
    }

    let title = sanitize_tag_text(&input.title);
    let artist = sanitize_tag_text(&input.artist);
    let album = sanitize_tag_text(&input.album);
    let year = validate_year(&input.year)?;
    let track_number = validate_track_number(&input.track_number)?;
    let cover_prepared = match &input.cover {
        CoverEdit::Keep => None,
        CoverEdit::Remove => Some(None),
        CoverEdit::Set { bytes, downscale } => Some(Some(prepare_cover(bytes, *downscale)?)),
    };

    let tmp = temp_path_for(path);
    let mut guard = TempCleanup(Some(tmp.clone()));
    std::fs::copy(path, &tmp).map_err(classify_io_err)?;

    {
        let mut tagged = probe_with_ext(&tmp, path)?;

        let primary_type = tagged.file_type().primary_tag_type();
        if tagged.primary_tag().is_none() {
            tagged.insert_tag(Tag::new(primary_type));
        }
        let tag = tagged
            .primary_tag_mut()
            .ok_or_else(|| TagEditorError::Io("Could not open primary tag".into()))?;

        if title.is_empty() {
            tag.remove_title();
        } else {
            tag.set_title(title.clone());
        }
        if artist.is_empty() {
            tag.remove_artist();
        } else {
            tag.set_artist(artist.clone());
        }
        if album.is_empty() {
            tag.remove_album();
        } else {
            tag.set_album(album.clone());
        }
        match year {
            Some(y) => tag.set_date(Timestamp {
                year: y as u16,
                ..Default::default()
            }),
            None => tag.remove_date(),
        }
        match track_number {
            Some(n) => tag.set_track(n),
            None => tag.remove_track(),
        }

        if let Some(cover_opt) = cover_prepared {
            while tag.picture_count() > 0 {
                tag.remove_picture(0);
            }
            if let Some((bytes, mime)) = cover_opt {
                let pic = Picture::unchecked(bytes)
                    .pic_type(PictureType::CoverFront)
                    .mime_type(mime)
                    .build();
                tag.push_picture(pic);
            }
        }

        tagged
            .save_to_path(&tmp, WriteOptions::default())
            .map_err(|e| TagEditorError::Io(e.to_string()))?;
    }

    // Verify by re-reading the temp file before replacing the original.
    {
        let verify =
            probe_with_ext(&tmp, path).map_err(|e| TagEditorError::VerifyFailed(e.to_string()))?;
        let tag = verify
            .primary_tag()
            .or_else(|| verify.first_tag())
            .ok_or_else(|| TagEditorError::VerifyFailed("missing primary tag".into()))?;
        let got_title = tag.title().map(|s| s.into_owned()).unwrap_or_default();
        let got_artist = tag.artist().map(|s| s.into_owned()).unwrap_or_default();
        let got_album = tag.album().map(|s| s.into_owned()).unwrap_or_default();
        if got_title != title
            || got_artist != artist
            || got_album != album
            || tag.date().map(|d| u32::from(d.year)) != year
            || tag.track() != track_number
        {
            return Err(TagEditorError::VerifyFailed(
                "re-read tags did not match written values".into(),
            ));
        }
    }

    let backup = if make_backup {
        Some(backup_original(path, data_dir)?)
    } else {
        None
    };

    replace_with_retry(&tmp, path)?;
    guard.0 = None;

    let meta = local_tags::read_meta(path, covers_dir);
    let updated = local_tags::to_track("local-updated", path, meta);
    Ok((updated, backup))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, RgbImage};
    use lofty::tag::{ItemKey, ItemValue};

    /// Minimal valid MP3 (two MPEG1 Layer3 128kbps 44.1kHz frames) for lofty write tests.
    fn write_minimal_mp3(path: &Path) {
        let mut frame = vec![0u8; 417];
        frame[0] = 0xFF;
        frame[1] = 0xFB;
        frame[2] = 0x90;
        frame[3] = 0x00;
        let mut out = frame.clone();
        out.extend_from_slice(&frame);
        std::fs::write(path, out).unwrap();
    }

    fn make_png(w: u32, h: u32) -> Vec<u8> {
        let img = DynamicImage::ImageRgb8(RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([(x % 255) as u8, (y % 255) as u8, 128])
        }));
        let mut out = Vec::new();
        img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    #[test]
    fn format_check_allows_only_mp3_m4a_flac() {
        assert!(is_writable_format(Path::new("a.mp3")));
        assert!(is_writable_format(Path::new("a.M4A")));
        assert!(is_writable_format(Path::new("a.flac")));
        assert!(!is_writable_format(Path::new("a.wav")));
        assert!(!is_writable_format(Path::new("a.ogg")));
        assert!(!is_writable_format(Path::new("a.opus")));
    }

    #[test]
    fn sanitization_and_validation_work() {
        let cleaned = sanitize_tag_text("  Hello\0\x07World\n  ");
        assert_eq!(cleaned, "HelloWorld");
        assert_eq!(validate_year("").unwrap(), None);
        assert_eq!(validate_year("2024").unwrap(), Some(2024));
        assert!(validate_year("999").is_err());
        assert!(validate_year("abc").is_err());
        assert_eq!(validate_track_number("").unwrap(), None);
        assert_eq!(validate_track_number("7").unwrap(), Some(7));
        assert!(validate_track_number("0").is_err());
    }

    #[test]
    fn cover_validation_rejects_bad_bytes_oversized_and_downscales_when_requested() {
        assert_eq!(
            prepare_cover(b"not an image", false).unwrap_err(),
            TagEditorError::UnsupportedCoverFormat
        );
        let too_big = vec![0u8; MAX_COVER_BYTES + 1];
        assert_eq!(
            prepare_cover(&too_big, false).unwrap_err(),
            TagEditorError::CoverTooLarge
        );
        let big_png = make_png(1200, 600);
        let (resized, mime) = prepare_cover(&big_png, true).unwrap();
        assert_eq!(mime, MimeType::Png);
        let decoded = image::load_from_memory(&resized).unwrap();
        assert!(decoded.width() <= COVER_DOWNSCALE_MAX_PX);
        assert!(decoded.height() <= COVER_DOWNSCALE_MAX_PX);
    }

    #[test]
    fn save_tags_preserves_replaygain_and_custom_tags_creates_backup_and_cleans_tmp() {
        let base = std::env::temp_dir().join(format!("wt-taged-{}", uuid::Uuid::new_v4()));
        let data_dir = base.join("data");
        let covers_dir = data_dir.join("covers");
        std::fs::create_dir_all(&covers_dir).unwrap();
        let mp3 = base.join("song.mp3");
        write_minimal_mp3(&mp3);

        // Seed ReplayGain and an unrelated custom frame.
        {
            let mut tagged = Probe::open(&mp3).unwrap().read().unwrap();
            let pt = tagged.file_type().primary_tag_type();
            let mut tag = Tag::new(pt);
            tag.set_title("Old Title".into());
            tag.insert_text(ItemKey::ReplayGainTrackGain, "-6.5 dB".into());
            tag.insert_text(ItemKey::Comment, "keep-me-intact".into());
            tagged.insert_tag(tag);
            tagged.save_to_path(&mp3, WriteOptions::default()).unwrap();
        }
        let original_bytes = std::fs::read(&mp3).unwrap();

        // Invalid input leaves original byte-identical and no .whytify-tmp left behind.
        let bad = TagEditInput {
            title: "New Title".into(),
            year: "invalid".into(),
            ..Default::default()
        };
        assert!(save_tags_blocking(&mp3, &bad, &data_dir, &covers_dir, true).is_err());
        assert_eq!(std::fs::read(&mp3).unwrap(), original_bytes);
        assert!(!temp_path_for(&mp3).exists());

        // Valid save updates tags, preserves ReplayGain + comment, writes backup, removes temp file.
        let png = make_png(64, 64);
        let good = TagEditInput {
            title: "New Title".into(),
            artist: "New Artist".into(),
            album: "New Album".into(),
            year: "2025".into(),
            track_number: "3".into(),
            cover: CoverEdit::Set {
                bytes: png,
                downscale: false,
            },
        };
        let (updated, backup) =
            save_tags_blocking(&mp3, &good, &data_dir, &covers_dir, true).unwrap();
        assert!(!temp_path_for(&mp3).exists());
        assert!(backup.unwrap().is_file());
        assert_eq!(updated.title.as_str(), "New Title");
        assert_eq!(updated.artists_label(), "New Artist");
        assert_eq!(
            updated.album.as_ref().map(|a| a.title.as_str()),
            Some("New Album")
        );

        let reread = Probe::open(&mp3).unwrap().read().unwrap();
        let tag = reread.primary_tag().unwrap();
        assert_eq!(tag.title().as_deref(), Some("New Title"));
        assert_eq!(tag.date().map(|d| d.year), Some(2025));
        assert_eq!(tag.track(), Some(3));
        assert_eq!(tag.picture_count(), 1);
        let has_rg = tag.items().any(|i| {
            i.key() == ItemKey::ReplayGainTrackGain
                && matches!(i.value(), ItemValue::Text(v) if v == "-6.5 dB")
        });
        let has_comment = tag.items().any(|i| {
            i.key() == ItemKey::Comment
                && matches!(i.value(), ItemValue::Text(v) if v == "keep-me-intact")
        });
        assert!(has_rg, "ReplayGain tag must be preserved");
        assert!(has_comment, "unrelated tags must be preserved");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn backup_pruning_caps_at_20_files() {
        let base = std::env::temp_dir().join(format!("wt-bkprune-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&base).unwrap();
        for i in 0..25usize {
            let p = base.join(format!("song_{i:02}.mp3"));
            std::fs::write(&p, b"abc").unwrap();
        }
        prune_backups(&base);
        let remaining = std::fs::read_dir(&base).unwrap().count();
        assert_eq!(remaining, MAX_TAG_BACKUPS);
        let _ = std::fs::remove_dir_all(&base);
    }
}
