use rikka_vector::Transform;

use crate::render::filters::{Image, premultiplied};
use crate::tree::filters::{Light, Lighting, Reflection};

#[derive(Clone, Copy, Debug)]
struct Vector {
    x: f32,
    y: f32,
    z: f32,
}

impl Vector {
    fn new([x, y, z]: [f32; 3]) -> Vector {
        Vector { x, y, z }
    }

    fn dot(self, other: Vector) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    fn scaled(self, factor: f32) -> Vector {
        Vector {
            x: self.x * factor,
            y: self.y * factor,
            z: self.z * factor,
        }
    }

    fn minus(self, other: Vector) -> Vector {
        Vector {
            x: self.x - other.x,
            y: self.y - other.y,
            z: self.z - other.z,
        }
    }
}

#[derive(Clone, Copy)]
enum Source {
    Distant(Vector),
    Point(Vector),
    Spot {
        position: Vector,
        direction: Vector,
        exponent: f32,
        cone: Option<f32>,
    },
}

impl Source {
    fn new(light: Light) -> Source {
        match light {
            Light::Distant { azimuth, elevation } => {
                let (azimuth, elevation) = (azimuth.to_radians(), elevation.to_radians());
                Source::Distant(Vector {
                    x: azimuth.cos() * elevation.cos(),
                    y: azimuth.sin() * elevation.cos(),
                    z: elevation.sin(),
                })
            }
            Light::Point { position } => Source::Point(Vector::new(position)),
            Light::Spot {
                position,
                target,
                exponent,
                cone,
            } => {
                let position = Vector::new(position);
                let axis = Vector::new(target).minus(position);
                let length = axis.length();
                Source::Spot {
                    position,
                    direction: match length > 0.0 {
                        true => axis.scaled(1.0 / length),
                        false => axis,
                    },
                    exponent,
                    cone: cone.map(|angle| angle.to_radians().cos()),
                }
            }
        }
    }
}

struct Pixels {
    scale: [f32; 2],
    origin: [f32; 2],
}

impl Pixels {
    fn new(local: &Transform) -> Pixels {
        Pixels {
            scale: [local.xx.hypot(local.yx), local.xy.hypot(local.yy)],
            origin: [local.dx, local.dy],
        }
    }

    fn user(&self, x: usize, y: usize) -> (f32, f32) {
        (
            (x as f32 - self.origin[0]) / self.scale[0],
            (y as f32 - self.origin[1]) / self.scale[1],
        )
    }
}

fn alpha(image: &Image, x: usize, y: usize) -> f32 {
    f32::from(image.data[(y * image.width + x) * 4 + 3])
}

fn slopes(image: &Image, x: usize, y: usize) -> (f32, f32) {
    let (width, height) = (image.width, image.height);
    let columns = match (x > 0, x + 1 < width) {
        (true, true) => (x - 1, x + 1),
        (false, true) => (x, x + 1),
        (true, false) => (x - 1, x),
        (false, false) => (x, x),
    };
    let rows = match (y > 0, y + 1 < height) {
        (true, true) => (y - 1, y + 1),
        (false, true) => (y, y + 1),
        (true, false) => (y - 1, y),
        (false, false) => (y, y),
    };
    let weighted = |first: usize, last: usize, center: usize| -> Vec<(usize, f32)> {
        match (first < center, last > center) {
            (true, true) => vec![(first, 1.0), (center, 2.0), (last, 1.0)],
            (false, true) => vec![(center, 2.0), (last, 1.0)],
            (true, false) => vec![(first, 1.0), (center, 2.0)],
            (false, false) => vec![(center, 1.0)],
        }
    };
    let horizontal = match columns.1 > columns.0 {
        true => {
            let taps = weighted(rows.0, rows.1, y);
            let total: f32 = taps.iter().map(|(_, weight)| weight).sum();
            let difference: f32 = taps
                .iter()
                .map(|(row, weight)| {
                    weight * (alpha(image, columns.1, *row) - alpha(image, columns.0, *row))
                })
                .sum();
            difference * 2.0 / (total * (columns.1 - columns.0) as f32)
        }
        false => 0.0,
    };
    let vertical = match rows.1 > rows.0 {
        true => {
            let taps = weighted(columns.0, columns.1, x);
            let total: f32 = taps.iter().map(|(_, weight)| weight).sum();
            let difference: f32 = taps
                .iter()
                .map(|(column, weight)| {
                    weight * (alpha(image, *column, rows.1) - alpha(image, *column, rows.0))
                })
                .sum();
            difference * 2.0 / (total * (rows.1 - rows.0) as f32)
        }
        false => 0.0,
    };
    (horizontal / 255.0, vertical / 255.0)
}

fn spotlight(
    pixels: &Pixels,
    to_light: Vector,
    distance: f32,
    direction: Vector,
    exponent: f32,
    cone: Option<f32>,
) -> f32 {
    let cosine = -to_light.dot(direction);
    if cosine <= 0.0 {
        return 0.0;
    }
    let lit = cosine.powf(exponent);
    match cone {
        Some(limit) => {
            let change_x = cosine.mul_add(to_light.x, direction.x) / distance / pixels.scale[0];
            let change_y = cosine.mul_add(to_light.y, direction.y) / distance / pixels.scale[1];
            let change = change_x.hypot(change_y);
            lit * ((cosine - limit) / change + 0.5).clamp(0.0, 1.0)
        }
        None => lit,
    }
}

pub(crate) fn lit(input: &Image, lighting: &Lighting, local: &Transform, linear: bool) -> Image {
    let (width, height) = (input.width, input.height);
    let mut out = Image::blank(width, height, linear);
    if width < 2 || height < 2 {
        return out;
    }
    let source = Source::new(lighting.light);
    let pixels = Pixels::new(local);
    let color = premultiplied(lighting.color, linear).map(|channel| channel * 255.0);
    let height_scale = lighting.surface_scale;
    for (index, pixel) in out.data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (index % width, index / width);
        let (user_x, user_y) = pixels.user(x, y);
        let surface = Vector {
            x: user_x,
            y: user_y,
            z: alpha(input, x, y) / 255.0 * height_scale,
        };
        let (light, intensity) = match source {
            Source::Distant(direction) => (direction, 1.0),
            Source::Point(position) => {
                let towards = position.minus(surface);
                (towards.scaled(1.0 / towards.length()), 1.0)
            }
            Source::Spot {
                position,
                direction,
                exponent,
                cone,
            } => {
                let towards = position.minus(surface);
                let distance = towards.length();
                let light = towards.scaled(1.0 / distance);
                let intensity = spotlight(&pixels, light, distance, direction, exponent, cone);
                (light, intensity)
            }
        };
        let (slope_x, slope_y) = slopes(input, x, y);
        let raw = Vector {
            x: -height_scale * pixels.scale[0] * slope_x,
            y: -height_scale * pixels.scale[1] * slope_y,
            z: 1.0,
        };
        let normal = raw.scaled(1.0 / raw.length());
        let factor = match lighting.reflection {
            Reflection::Diffuse { constant } => normal.dot(light) * intensity * constant,
            Reflection::Specular { constant, exponent } => {
                let halfway = Vector {
                    x: light.x,
                    y: light.y,
                    z: light.z + 1.0,
                };
                let cosine = normal.dot(halfway) / halfway.length();
                cosine.max(0.0).powf(exponent) * intensity * constant
            }
        };
        let channel = |value: f32| (value * factor).clamp(0.0, 255.0).round() as u8;
        let (red, green, blue) = (channel(color[0]), channel(color[1]), channel(color[2]));
        let alpha = match lighting.reflection {
            Reflection::Diffuse { .. } => 255,
            Reflection::Specular { .. } => red.max(green).max(blue),
        };
        *pixel = [red, green, blue, alpha];
    }
    out
}
