//! Unit tests for attachment name sanitization, size limits, and the read allowlist.

use tempfile::tempdir;

use super::*;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR-not-a-real-image";

fn input(name: &str, mime: &str, bytes: &[u8]) -> AttachmentInput {
    AttachmentInput {
        name: name.to_string(),
        mime: mime.to_string(),
        data_base64: BASE64.encode(bytes),
    }
}

#[test]
fn file_names_are_reduced_to_one_safe_component() {
    assert_eq!(
        sanitize_file_name("photo 1 (final).PNG").unwrap(),
        "photo_1__final_.PNG"
    );
    assert_eq!(
        sanitize_file_name("  ...hidden.txt ").unwrap(),
        "hidden.txt"
    );
    assert_eq!(sanitize_file_name("写真.png").unwrap(), "写真.png");
    assert_eq!(sanitize_file_name("").unwrap(), "attachment");
    assert_eq!(sanitize_file_name("...").unwrap(), "attachment");

    let long = format!("{}.jpeg", "a".repeat(400));
    let short = sanitize_file_name(&long).unwrap();
    assert_eq!(short.chars().count(), 96);
    assert!(short.ends_with(".jpeg"));
}

#[test]
fn path_traversal_names_are_rejected() {
    for name in [
        "../secrets.txt",
        "..",
        ".",
        "a/b.png",
        "..\\..\\boot.ini",
        "/etc/passwd",
        "nul\0.png",
    ] {
        assert!(sanitize_file_name(name).is_err(), "{name:?}");
    }
}

#[test]
fn oversized_and_malformed_attachments_are_rejected_before_writing() {
    let dir = tempdir().unwrap();
    let cache = dir.path().join("media-cache");

    // 26 MB once decoded; rejected from the encoded length alone.
    let huge = AttachmentInput {
        name: "huge.bin".into(),
        mime: "application/octet-stream".into(),
        data_base64: "A".repeat(26 * 1024 * 1024 / 3 * 4),
    };
    assert!(store_attachments(&cache, &[huge]).is_err());

    // Individually fine, together over the limit.
    let half = vec![0u8; 13 * 1024 * 1024];
    let pair = [
        input("a.bin", "application/octet-stream", &half),
        input("b.bin", "application/octet-stream", &half),
    ];
    assert!(store_attachments(&cache, &pair).is_err());

    let mut bad_base64 = input("a.png", "image/png", PNG);
    bad_base64.data_base64 = "not base64 !!".into();
    assert!(store_attachments(&cache, &[bad_base64]).is_err());
    assert!(store_attachments(&cache, &[input("a.png", "image", PNG)]).is_err());
    assert!(store_attachments(&cache, &[input("a.png", "image/png", b"")]).is_err());
    assert!(store_attachments(&cache, &[input("../a.png", "image/png", PNG)]).is_err());
    let many: Vec<AttachmentInput> = (0..17).map(|_| input("a.png", "image/png", PNG)).collect();
    assert!(store_attachments(&cache, &many).is_err());

    assert!(
        !cache.exists(),
        "nothing may be written for a rejected message"
    );
}

#[test]
fn stored_attachments_round_trip_as_data_urls() {
    let dir = tempdir().unwrap();
    let cache = dir.path().join("media-cache");
    let mut with_data_url = input("shot.png", "IMAGE/PNG", PNG);
    with_data_url.data_base64 = format!("data:image/png;base64,{}", with_data_url.data_base64);
    let stored = store_attachments(
        &cache,
        &[with_data_url, input("shot.png", "image/png", PNG)],
    )
    .unwrap();

    assert_eq!(stored.len(), 2);
    assert_ne!(stored[0].path, stored[1].path, "same name must not collide");
    for file in &stored {
        assert!(Path::new(&file.path).starts_with(&cache));
        assert_eq!(file.mime, "image/png");
        assert_eq!(file.name.as_deref(), Some("shot.png"));
        assert_eq!(file.size, Some(PNG.len() as u64));
        assert_eq!(fs::read(&file.path).unwrap(), PNG);
    }

    let (mime, data_url) = read_attachment_data_url(dir.path(), &stored[0].path).unwrap();
    assert_eq!(mime, "image/png");
    assert_eq!(
        data_url,
        format!("data:image/png;base64,{}", BASE64.encode(PNG))
    );
}

#[test]
fn reads_outside_the_media_directories_are_refused() {
    let dir = tempdir().unwrap();
    let cache = dir.path().join("media-cache");
    fs::create_dir_all(&cache).unwrap();
    let outside = dir.path().join("index.sqlite3");
    fs::write(&outside, PNG).unwrap();
    let inside = cache.join("ok.png");
    fs::write(&inside, PNG).unwrap();

    assert!(read_attachment_data_url(dir.path(), inside.to_str().unwrap()).is_ok());
    assert!(read_attachment_data_url(dir.path(), outside.to_str().unwrap()).is_err());
    let traversal = cache.join("..").join("index.sqlite3");
    assert!(read_attachment_data_url(dir.path(), traversal.to_str().unwrap()).is_err());
    assert!(read_attachment_data_url(dir.path(), "media-cache/ok.png").is_err());
    assert!(read_attachment_data_url(dir.path(), cache.to_str().unwrap()).is_err());
    assert!(read_attachment_data_url(dir.path(), "/definitely/missing.png").is_err());

    #[cfg(unix)]
    {
        let link = cache.join("escape.png");
        std::os::unix::fs::symlink(&outside, &link).unwrap();
        assert!(read_attachment_data_url(dir.path(), link.to_str().unwrap()).is_err());
    }
}

#[test]
fn only_allowlisted_image_types_within_the_size_limit_are_readable() {
    let dir = tempdir().unwrap();
    let media = dir.path().join("media");
    fs::create_dir_all(&media).unwrap();

    let script = media.join("page.html");
    fs::write(&script, b"<script>alert(1)</script>").unwrap();
    assert!(read_attachment_data_url(dir.path(), script.to_str().unwrap()).is_err());
    // The extension is not trusted; the content decides.
    let disguised = media.join("disguised.png");
    fs::write(&disguised, b"<svg onload=alert(1)>").unwrap();
    assert!(read_attachment_data_url(dir.path(), disguised.to_str().unwrap()).is_err());

    let too_big = media.join("big.png");
    let file = fs::File::create(&too_big).unwrap();
    file.set_len(MAX_READ_BYTES + 1).unwrap();
    assert!(read_attachment_data_url(dir.path(), too_big.to_str().unwrap()).is_err());

    assert_eq!(
        sniff_image_mime(b"\xFF\xD8\xFF\xE0rest"),
        Some("image/jpeg")
    );
    assert_eq!(sniff_image_mime(b"GIF89a..."), Some("image/gif"));
    assert_eq!(
        sniff_image_mime(b"RIFF\x10\x00\x00\x00WEBPVP8 "),
        Some("image/webp")
    );
    assert_eq!(sniff_image_mime(b"%PDF-1.7"), None);
}
