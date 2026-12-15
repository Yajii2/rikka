use youtube_api::{Form, Video, VideoId};
use youtube_download::file_stem;

fn titled(title: &str) -> Video {
    let mut video = Video::bare(VideoId::new("dQw4w9WgXcQ"), Form::Regular);
    video.title = title.to_owned();
    video
}

#[test]
fn file_stem_keeps_title_and_id_without_path_separators() {
    assert_eq!(
        file_stem(&titled("AC/DC: Live? <2026>")),
        "AC_DC_ Live_ _2026_ [dQw4w9WgXcQ]"
    );
}

#[test]
fn file_stem_falls_back_to_id_for_empty_titles() {
    assert_eq!(file_stem(&titled(" ... ")), "dQw4w9WgXcQ");
}
