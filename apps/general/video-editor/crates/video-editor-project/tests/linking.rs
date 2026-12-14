use video_editor_project::{
    ClipId, Document, EXTENSION, Edit, Error, Excerpt, Placing, Project, Streams, save,
};

use crate::support::{applied, clip, clips_on, film, imported, song};

fn detached() -> (Project, ClipId, ClipId) {
    let (project, ids) = imported(vec![film("talk", 4)]);
    let (project, applied) = project.apply(&Edit::Detach(ids)).expect("detaching");
    let selected = applied.selected.expect("both sides");
    (project, selected[0], selected[1])
}

#[test]
fn detaching_moves_the_sound_onto_a_linked_layer() {
    let (project, picture, sound) = detached();

    let (picture_layer, picture_clip) = project.locate(picture).expect("the picture");
    let (sound_layer, sound_clip) = project.locate(sound).expect("the sound");
    assert_eq!((picture_layer, sound_layer), (0, 1));
    assert_eq!(picture_clip.streams(), Some(Streams::Picture));
    assert_eq!(sound_clip.streams(), Some(Streams::Sound));
    assert!(project.is_visual(picture_clip) && !project.has_sound(picture_clip));
    assert!(project.has_sound(sound_clip) && !project.is_visual(sound_clip));
    assert_eq!(picture_clip.link(), sound_clip.link());
    assert_eq!(project.linked(&[picture]), vec![picture, sound]);
    let voices: Vec<ClipId> = project
        .voices_at(10.0)
        .iter()
        .map(|voice| voice.clip.id())
        .collect();
    assert_eq!(voices, vec![sound]);
    assert_eq!(project.visuals_at(10).count(), 1);
}

#[test]
fn split_halves_stay_linked_pairwise() {
    let (project, picture, sound) = detached();
    let project = applied(
        &project,
        Edit::Split {
            clips: vec![picture, sound],
            at: 50,
        },
    );

    let links = |layer| -> Vec<_> {
        clips_on(&project, layer)
            .iter()
            .map(|clip| clip.link().expect("linked"))
            .collect()
    };
    let (pictures, sounds) = (links(0), links(1));
    assert_eq!(pictures, sounds);
    assert_ne!(pictures[0], pictures[1]);
}

#[test]
fn moving_one_side_reports_the_sync_offset() {
    let (project, picture, sound) = detached();
    assert_eq!(project.sync_offsets().get(&sound).copied(), None);

    let project = applied(
        &project,
        Edit::Move {
            clips: vec![sound],
            by: 3,
            across: 0,
        },
    );

    assert_eq!(project.sync_offsets().get(&sound).copied(), Some(3));
    assert_eq!(project.sync_offsets().get(&picture).copied(), Some(-3));
}

#[test]
fn a_link_left_alone_dissolves() {
    let (project, picture, sound) = detached();
    let project = applied(&project, Edit::Delete(vec![sound]));
    assert_eq!(clip(&project, picture).link(), None);

    let (project, picture, sound) = detached();
    let project = applied(&project, Edit::Unlink(vec![picture]));
    assert_eq!(clip(&project, sound).link(), None);

    let project = applied(&project, Edit::Link(vec![picture, sound]));
    assert_eq!(project.linked(&[sound]), vec![sound, picture]);
    assert!(matches!(
        project.apply(&Edit::Link(vec![picture])),
        Err(Error::NothingToLink)
    ));
}

#[test]
fn rolling_only_the_sound_makes_a_j_cut_and_linked_ripples_keep_sync() {
    let excerpt = |name| Excerpt {
        media: film(name, 4),
        source: 10..60,
        streams: Streams::Both,
    };
    let (project, laid) = Project::new()
        .apply(&Edit::Lay {
            excerpts: vec![excerpt("first"), excerpt("second")],
            at: 0,
            layer: 0,
            placing: Placing::Overwrite,
        })
        .expect("laying");
    let ids = laid.selected.expect("the laid clips");
    let (project, detached) = project.apply(&Edit::Detach(ids)).expect("detaching");
    let sides = detached.selected.expect("the sides");
    let (first_picture, first_sound, second_picture, second_sound) =
        (sides[0], sides[1], sides[2], sides[3]);

    let rolled = applied_roll(&project, second_sound, -5);
    assert_eq!(clip(&rolled, second_sound).start(), 45);
    assert_eq!(clip(&rolled, first_sound).end(), 45);
    assert_eq!(clip(&rolled, second_picture).start(), 50);
    assert_eq!(rolled.sync_offsets().get(&second_sound).copied(), None);

    let rippled = applied(
        &project,
        Edit::RippleTrim {
            clips: vec![first_picture, first_sound],
            edge: video_editor_project::Edge::Tail,
            by: -20,
        },
    );
    assert_eq!(clip(&rippled, first_picture).end(), 30);
    assert_eq!(clip(&rippled, first_sound).end(), 30);
    assert_eq!(clip(&rippled, second_picture).start(), 30);
    assert_eq!(rippled.sync_offsets().get(&second_sound).copied(), None);
}

fn applied_roll(project: &Project, into: ClipId, by: i64) -> Project {
    applied(
        project,
        Edit::Roll {
            edit_points: vec![video_editor_project::EditPoint::head(into)],
            by,
        },
    )
}

#[test]
fn detaching_needs_picture_and_sound() {
    let (project, ids) = imported(vec![song("theme", 4)]);
    assert!(matches!(
        project.apply(&Edit::Detach(ids)),
        Err(Error::NotDetachable)
    ));
}

#[test]
fn streams_and_links_round_trip_through_file() {
    let folder = tempfile::tempdir().expect("a folder");
    let path = folder.path().join(format!("linked.{EXTENSION}"));
    let (project, _, sound) = detached();
    let project = applied(
        &project,
        Edit::Move {
            clips: vec![sound],
            by: 5,
            across: 1,
        },
    );

    save(&project, &path).expect("saving");
    let document = Document::open(&path).expect("opening");

    assert_eq!(**document.project(), project);
}

#[test]
fn laying_overwrites_or_inserts_source_ranges() {
    let excerpt = |streams| Excerpt {
        media: film("insert", 4),
        source: 10..30,
        streams,
    };
    let cases = [
        (
            Placing::Overwrite,
            vec![(0, 50, 0), (50, 20, 10), (70, 30, 70)],
        ),
        (
            Placing::Insert,
            vec![(0, 50, 0), (50, 20, 10), (70, 50, 50)],
        ),
    ];
    for (placing, expected) in cases {
        let (project, _) = imported(vec![film("base", 4)]);
        let project = applied(
            &project,
            Edit::Lay {
                excerpts: vec![excerpt(Streams::Both)],
                at: 50,
                layer: 0,
                placing,
            },
        );

        let spans: Vec<(i64, i64, i64)> = clips_on(&project, 0)
            .iter()
            .map(|clip| (clip.start(), clip.length(), clip.source_in()))
            .collect();
        assert_eq!(spans, expected, "{placing:?}");
    }

    let (project, applied) = Project::new()
        .apply(&Edit::Lay {
            excerpts: vec![excerpt(Streams::Sound), excerpt(Streams::Picture)],
            at: 0,
            layer: 2,
            placing: Placing::Overwrite,
        })
        .expect("laying");
    let laid = applied.selected.expect("the laid clips");
    assert!(project.has_sound(clip(&project, laid[0])));
    assert!(!project.is_visual(clip(&project, laid[0])));
    assert_eq!(clip(&project, laid[1]).start(), 20);
    assert!(!project.has_sound(clip(&project, laid[1])));
}

#[test]
fn laying_refuses_what_the_media_lacks() {
    let lay = |media, source, streams| {
        Project::new().apply(&Edit::Lay {
            excerpts: vec![Excerpt {
                media,
                source,
                streams,
            }],
            at: 0,
            layer: 0,
            placing: Placing::Overwrite,
        })
    };
    assert!(matches!(
        lay(song("theme", 4), 0..10, Streams::Picture),
        Err(Error::NoStream(_))
    ));
    assert!(matches!(
        lay(film("talk", 4), 90..101, Streams::Both),
        Err(Error::OutOfReach)
    ));
}
