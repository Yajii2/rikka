use animator_panorama::{EYE_DISTANCE, Eye, Panorama, Rig, levelled};
use glam::camera::rh::view::look_to_mat4;
use glam::{Mat4, Quat, Vec3};

const TOLERANCE: f32 = 1e-4;

#[test]
fn stereo_eyes_stand_apart_across_their_view() {
    for panorama in [Panorama::Stereo, Panorama::Vr180] {
        let rig = Rig::new(panorama, 512, EYE_DISTANCE);
        for tile in rig.tiles() {
            let placed = tile.view(Mat4::IDENTITY).inverse();
            let position = placed.w_axis.truncate();
            let forward = -placed.z_axis.truncate();
            let right = placed.x_axis.truncate();
            let flat = Vec3::new(forward.x, 0.0, forward.z);
            assert!(position.length() <= EYE_DISTANCE / 2.0 + TOLERANCE);
            assert!(position.y.abs() < TOLERANCE);
            assert!(position.dot(flat).abs() < TOLERANCE);
            let side = position.dot(right);
            match tile.eye() {
                Eye::Centre => assert!(position.length() < TOLERANCE),
                Eye::Left => assert!(side < 0.0, "{panorama:?} {side}"),
                Eye::Right => assert!(side > 0.0, "{panorama:?} {side}"),
            }
            if tile.eye() != Eye::Centre && forward.y.abs() < TOLERANCE {
                assert!((position.length() - EYE_DISTANCE / 2.0).abs() < TOLERANCE);
            }
        }
    }
}

#[test]
fn mono_panoramas_look_from_one_point() {
    let rig = Rig::new(Panorama::Mono, 512, EYE_DISTANCE);
    for tile in rig.tiles() {
        assert_eq!(tile.eye(), Eye::Centre);
        let position = tile.view(Mat4::IDENTITY).inverse().w_axis.truncate();
        assert!(position.length() < TOLERANCE);
    }
}

#[test]
fn levelled_views_keep_place_and_heading() {
    let eye = Vec3::new(1.0, 2.0, 3.0);
    let heading = Quat::from_rotation_y(0.5);
    let tilted = heading * Quat::from_rotation_x(-0.7) * Quat::from_rotation_z(0.2);
    let view = Mat4::from_rotation_translation(tilted, eye).inverse();
    let placed = levelled(view).inverse();
    assert!(placed.w_axis.truncate().distance(eye) < TOLERANCE);
    assert!(placed.y_axis.truncate().distance(Vec3::Y) < TOLERANCE);
    let forward = -placed.z_axis.truncate();
    assert!(forward.distance(heading * Vec3::NEG_Z) < TOLERANCE);
}

#[test]
fn levelled_views_looking_straight_down_face_the_top_of_the_picture() {
    let top = Vec3::new(1.0, 0.0, -1.0).normalize();
    let view = look_to_mat4(Vec3::ZERO, Vec3::NEG_Y, top);
    let forward = -levelled(view).inverse().z_axis.truncate();
    assert!(forward.distance(top) < TOLERANCE);
}
