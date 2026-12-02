use cosmic::{
    Element, Theme,
    iced::{Color, Point, Rectangle, Size},
    widget,
};
use openscq30_lib::DeviceModel;

use crate::theme::SoundcorePalette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceFormFactor {
    Earbuds,
    OverEar,
    Speaker,
}

pub fn device_form_factor(model: DeviceModel) -> DeviceFormFactor {
    match model {
        DeviceModel::SoundcoreA3004
        | DeviceModel::SoundcoreA3005
        | DeviceModel::SoundcoreA3027
        | DeviceModel::SoundcoreA3028
        | DeviceModel::SoundcoreA3029
        | DeviceModel::SoundcoreA3030
        | DeviceModel::SoundcoreA3031
        | DeviceModel::SoundcoreA3033
        | DeviceModel::SoundcoreA3035
        | DeviceModel::SoundcoreA3040
        | DeviceModel::SoundcoreA3062
        | DeviceModel::SoundcoreD1402 => DeviceFormFactor::OverEar,
        DeviceModel::SoundcoreA3116 => DeviceFormFactor::Speaker,
        _ => DeviceFormFactor::Earbuds,
    }
}

pub fn device_artwork<'a, M: 'a>(model: Option<DeviceModel>, size: f32) -> Element<'a, M> {
    let form_factor = model.map_or(DeviceFormFactor::Earbuds, device_form_factor);
    widget::canvas(DeviceArtworkCanvas {
        form_factor,
        compact: false,
    })
    .width(size)
    .height(size * 0.78)
    .into()
}

pub fn compact_device_artwork<'a, M: 'a>(model: Option<DeviceModel>, size: f32) -> Element<'a, M> {
    let form_factor = model.map_or(DeviceFormFactor::Earbuds, device_form_factor);
    widget::canvas(DeviceArtworkCanvas {
        form_factor,
        compact: true,
    })
    .width(size)
    .height(size)
    .into()
}

pub fn earbuds_artwork<'a, M: 'a>(size: f32) -> Element<'a, M> {
    device_artwork(None, size)
}

struct DeviceArtworkCanvas {
    form_factor: DeviceFormFactor,
    compact: bool,
}

impl<M> widget::canvas::Program<M, Theme, cosmic::Renderer> for DeviceArtworkCanvas {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &cosmic::Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: cosmic::iced::core::mouse::Cursor,
    ) -> Vec<widget::canvas::Geometry<cosmic::Renderer>> {
        let p = SoundcorePalette::from_theme(theme);
        let mut frame = widget::canvas::Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;

        let body_color = if p.is_dark {
            Color::from_rgb(0.19, 0.21, 0.25)
        } else {
            Color::from_rgb(0.24, 0.26, 0.31)
        };
        let highlight = if p.is_dark {
            Color::from_rgb(0.32, 0.35, 0.41)
        } else {
            Color::from_rgb(0.40, 0.43, 0.49)
        };
        let tip_color = if p.is_dark {
            Color::from_rgb(0.11, 0.12, 0.15)
        } else {
            Color::from_rgb(0.15, 0.17, 0.21)
        };
        let stroke_color = if p.is_dark {
            Color::from_rgba(1.0, 1.0, 1.0, 0.16)
        } else {
            Color::from_rgba(0.0, 0.0, 0.0, 0.20)
        };

        let unit = w.min(h / 0.85);
        let cx = w * 0.5;
        let cy = h * 0.48;

        match self.form_factor {
            DeviceFormFactor::Earbuds => {
                let ear_cy = h * 0.46;
                draw_earbud(
                    &mut frame,
                    Point::new(cx - unit * 0.19, ear_cy - unit * 0.04),
                    unit,
                    -1.0,
                    body_color,
                    highlight,
                    tip_color,
                    stroke_color,
                    p.accent,
                    self.compact,
                );
                draw_earbud(
                    &mut frame,
                    Point::new(cx + unit * 0.19, ear_cy + unit * 0.06),
                    unit,
                    1.0,
                    body_color,
                    highlight,
                    tip_color,
                    stroke_color,
                    p.accent,
                    self.compact,
                );
            }
            DeviceFormFactor::OverEar => {
                draw_over_ear(
                    &mut frame,
                    Point::new(cx, cy),
                    unit,
                    body_color,
                    highlight,
                    tip_color,
                    stroke_color,
                    p.accent,
                    self.compact,
                );
            }
            DeviceFormFactor::Speaker => {
                draw_speaker(
                    &mut frame,
                    Point::new(cx, cy),
                    unit,
                    body_color,
                    highlight,
                    tip_color,
                    stroke_color,
                    p.accent,
                    self.compact,
                );
            }
        }

        vec![frame.into_geometry()]
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_earbud(
    frame: &mut widget::canvas::Frame<cosmic::Renderer>,
    head_center: Point,
    unit: f32,
    dir: f32,
    body_color: Color,
    highlight: Color,
    tip_color: Color,
    stroke_color: Color,
    accent: Color,
    compact: bool,
) {
    let head_r = unit * 0.155;
    let stem_w = unit * 0.085;
    let stem_h = unit * 0.33;

    let tip_center = Point::new(
        head_center.x + dir * (head_r * 0.86),
        head_center.y + head_r * 0.12,
    );
    let tip_path = widget::canvas::Path::circle(tip_center, head_r * 0.55);
    frame.fill(&tip_path, tip_color);

    let stem_top = Point::new(head_center.x - stem_w * 0.5, head_center.y + head_r * 0.35);
    let stem_tilt = -dir * unit * 0.03;
    let stem = widget::canvas::Path::new(|b| {
        b.move_to(Point::new(stem_top.x, stem_top.y));
        b.line_to(Point::new(stem_top.x + stem_w, stem_top.y));
        b.line_to(Point::new(
            stem_top.x + stem_w + stem_tilt,
            stem_top.y + stem_h,
        ));
        b.bezier_curve_to(
            Point::new(
                stem_top.x + stem_w * 0.8 + stem_tilt,
                stem_top.y + stem_h + stem_w * 0.55,
            ),
            Point::new(
                stem_top.x + stem_w * 0.2 + stem_tilt,
                stem_top.y + stem_h + stem_w * 0.55,
            ),
            Point::new(stem_top.x + stem_tilt, stem_top.y + stem_h),
        );
        b.close();
    });
    frame.fill(&stem, body_color);
    frame.stroke(
        &stem,
        widget::canvas::Stroke::default()
            .with_color(stroke_color)
            .with_width(1.0),
    );

    let head = widget::canvas::Path::circle(head_center, head_r);
    frame.fill(&head, body_color);
    frame.stroke(
        &head,
        widget::canvas::Stroke::default()
            .with_color(stroke_color)
            .with_width(1.1),
    );

    let sheen = widget::canvas::Path::circle(
        Point::new(
            head_center.x - dir * head_r * 0.25,
            head_center.y - head_r * 0.25,
        ),
        head_r * 0.42,
    );
    frame.fill(
        &sheen,
        Color {
            a: 0.22,
            ..highlight
        },
    );

    if !compact {
        let line = widget::canvas::Path::line(
            Point::new(head_center.x + stem_tilt * 0.4, stem_top.y + stem_h * 0.22),
            Point::new(head_center.x + stem_tilt * 0.75, stem_top.y + stem_h * 0.65),
        );
        frame.stroke(
            &line,
            widget::canvas::Stroke::default()
                .with_color(Color { a: 0.55, ..accent })
                .with_width(1.8),
        );
    }

    let ring = widget::canvas::Path::circle(head_center, head_r * 0.28);
    frame.stroke(
        &ring,
        widget::canvas::Stroke::default()
            .with_color(Color {
                a: 0.55,
                ..highlight
            })
            .with_width(1.2),
    );

    let _ = Size::ZERO;
}

#[allow(clippy::too_many_arguments)]
fn draw_over_ear(
    frame: &mut widget::canvas::Frame<cosmic::Renderer>,
    center: Point,
    unit: f32,
    body_color: Color,
    highlight: Color,
    cushion_color: Color,
    stroke_color: Color,
    accent: Color,
    compact: bool,
) {
    let arch_r = unit * 0.30;
    let cup_center_y = center.y + unit * 0.11;
    let left_x = center.x - arch_r;
    let right_x = center.x + arch_r;

    // Headband arch
    let band = widget::canvas::Path::new(|b| {
        b.move_to(Point::new(left_x, cup_center_y - unit * 0.04));
        b.bezier_curve_to(
            Point::new(left_x, center.y - arch_r * 1.15),
            Point::new(right_x, center.y - arch_r * 1.15),
            Point::new(right_x, cup_center_y - unit * 0.04),
        );
    });
    let band_width = (unit * 0.075).max(3.5);
    frame.stroke(
        &band,
        widget::canvas::Stroke::default()
            .with_color(body_color)
            .with_width(band_width),
    );
    frame.stroke(
        &band,
        widget::canvas::Stroke::default()
            .with_color(stroke_color)
            .with_width(1.0),
    );

    // Top inner headband cushion highlight
    let inner_pad = widget::canvas::Path::new(|b| {
        b.move_to(Point::new(
            center.x - arch_r * 0.55,
            center.y - arch_r * 0.69,
        ));
        b.bezier_curve_to(
            Point::new(center.x - arch_r * 0.2, center.y - arch_r * 0.85),
            Point::new(center.x + arch_r * 0.2, center.y - arch_r * 0.85),
            Point::new(center.x + arch_r * 0.55, center.y - arch_r * 0.69),
        );
    });
    frame.stroke(
        &inner_pad,
        widget::canvas::Stroke::default()
            .with_color(highlight)
            .with_width((band_width * 0.45).max(2.0)),
    );

    // Left and right earcups
    for (dir, cup_x) in [(-1.0_f32, left_x), (1.0_f32, right_x)] {
        let cup_w = unit * 0.14;
        let cup_h = unit * 0.26;
        let cup_top = cup_center_y - cup_h * 0.5;

        // Inner cushion facing inward
        let pad_x = if dir < 0.0 {
            cup_x + cup_w * 0.12
        } else {
            cup_x - cup_w * 0.62
        };
        let pad = widget::canvas::Path::rounded_rectangle(
            Point::new(pad_x, cup_top + cup_h * 0.08),
            Size::new(cup_w * 0.52, cup_h * 0.84),
            (cup_w * 0.26).into(),
        );
        frame.fill(&pad, cushion_color);

        // Outer shell
        let shell_x = if dir < 0.0 {
            cup_x - cup_w * 0.52
        } else {
            cup_x - cup_w * 0.18
        };
        let shell = widget::canvas::Path::rounded_rectangle(
            Point::new(shell_x, cup_top),
            Size::new(cup_w * 0.72, cup_h),
            (cup_w * 0.36).into(),
        );
        frame.fill(&shell, body_color);
        frame.stroke(
            &shell,
            widget::canvas::Stroke::default()
                .with_color(stroke_color)
                .with_width(1.1),
        );

        if !compact {
            let accent_x = if dir < 0.0 {
                shell_x + cup_w * 0.25
            } else {
                shell_x + cup_w * 0.47
            };
            let accent_line = widget::canvas::Path::line(
                Point::new(accent_x, cup_top + cup_h * 0.24),
                Point::new(accent_x, cup_top + cup_h * 0.76),
            );
            frame.stroke(
                &accent_line,
                widget::canvas::Stroke::default()
                    .with_color(Color { a: 0.65, ..accent })
                    .with_width(1.8),
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_speaker(
    frame: &mut widget::canvas::Frame<cosmic::Renderer>,
    center: Point,
    unit: f32,
    body_color: Color,
    highlight: Color,
    grille_color: Color,
    stroke_color: Color,
    accent: Color,
    compact: bool,
) {
    let body_w = unit * 0.78;
    let body_h = unit * 0.32;
    let top_left = Point::new(center.x - body_w * 0.5, center.y - body_h * 0.5);

    let chassis = widget::canvas::Path::rounded_rectangle(
        top_left,
        Size::new(body_w, body_h),
        (body_h * 0.26).into(),
    );
    frame.fill(&chassis, body_color);
    frame.stroke(
        &chassis,
        widget::canvas::Stroke::default()
            .with_color(stroke_color)
            .with_width(1.2),
    );

    let grille_pad = unit * 0.03;
    let grille = widget::canvas::Path::rounded_rectangle(
        Point::new(top_left.x + grille_pad, top_left.y + grille_pad),
        Size::new(body_w - grille_pad * 2.0, body_h - grille_pad * 2.0),
        (body_h * 0.2).into(),
    );
    frame.fill(&grille, grille_color);

    // Dual drivers
    let driver_r = body_h * 0.27;
    for offset in [-body_w * 0.24, body_w * 0.24] {
        let driver_center = Point::new(center.x + offset, center.y);
        frame.stroke(
            &widget::canvas::Path::circle(driver_center, driver_r),
            widget::canvas::Stroke::default()
                .with_color(highlight)
                .with_width(1.5),
        );
        frame.fill(
            &widget::canvas::Path::circle(driver_center, driver_r * 0.42),
            body_color,
        );
    }

    if !compact {
        let badge = widget::canvas::Path::line(
            Point::new(center.x - unit * 0.06, center.y),
            Point::new(center.x + unit * 0.06, center.y),
        );
        frame.stroke(
            &badge,
            widget::canvas::Stroke::default()
                .with_color(accent)
                .with_width(2.2),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_device_models_to_form_factors() {
        assert_eq!(
            device_form_factor(DeviceModel::SoundcoreA3028),
            DeviceFormFactor::OverEar
        );
        assert_eq!(
            device_form_factor(DeviceModel::SoundcoreA3035),
            DeviceFormFactor::OverEar
        );
        assert_eq!(
            device_form_factor(DeviceModel::SoundcoreD1402),
            DeviceFormFactor::OverEar
        );
        assert_eq!(
            device_form_factor(DeviceModel::SoundcoreA3116),
            DeviceFormFactor::Speaker
        );
        assert_eq!(
            device_form_factor(DeviceModel::SoundcoreD1202C),
            DeviceFormFactor::Earbuds
        );
    }
}
