use crate::traffic::Sample;
use iced::{
    Color, Point, Rectangle, Renderer, Theme, mouse,
    widget::canvas::{self, Frame, Path, Stroke, Text},
};
pub const TEAL: Color = Color::from_rgb(0.22, 0.85, 0.73);
pub const PURPLE: Color = Color::from_rgb(0.66, 0.52, 0.98);
const MUTED: Color = Color::from_rgb(0.51, 0.58, 0.69);
pub struct Chart<'a> {
    pub samples: &'a std::collections::VecDeque<Sample>,
    pub now: f64,
    pub seconds: usize,
    pub megabytes: bool,
}
impl<M> canvas::Program<M> for Chart<'_> {
    type State = ();
    fn update(
        &self,
        _: &mut (),
        event: &canvas::Event,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Option<canvas::Action<M>> {
        if matches!(event, canvas::Event::Mouse(_)) {
            Some(canvas::Action::request_redraw())
        } else {
            None
        }
    }
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        let (left, top, right, bottom) = (
            46.0,
            52.0,
            (bounds.width - 18.0).max(70.0),
            (bounds.height - 32.0).max(85.0),
        );
        let (width, height) = (right - left, bottom - top);
        let start = self.now - self.seconds as f64;
        let samples: Vec<_> = self.samples.iter().filter(|s| s.time >= start).collect();
        let factor = if self.megabytes { 1e-6 } else { 8e-6 };
        let unit = if self.megabytes {
            "МБ/с"
        } else {
            "Мбит/с"
        };
        let max = samples
            .iter()
            .map(|p| p.rx.max(p.tx) * factor)
            .fold(0.1f64, f64::max);
        let ceiling = (max * 1.2 * 10.0).ceil() / 10.0;
        for i in 0..=4 {
            let y = top + height * i as f32 / 4.0;
            f.stroke(
                &Path::line(Point::new(left, y), Point::new(right, y)),
                Stroke::default()
                    .with_color(Color::from_rgb(0.15, 0.19, 0.25))
                    .with_width(1.0),
            );
            f.fill_text(Text {
                content: format!(
                    "{:.*}",
                    if ceiling < 1.0 { 2 } else { 1 },
                    ceiling * (1.0 - i as f64 / 4.0)
                ),
                position: Point::new(1.0, y - 7.0),
                color: MUTED,
                size: 11.0.into(),
                ..Default::default()
            });
        }
        for i in 0..=4 {
            let x = left + width * i as f32 / 4.0;
            f.stroke(
                &Path::line(Point::new(x, top), Point::new(x, bottom)),
                Stroke::default()
                    .with_color(Color::from_rgb(0.12, 0.16, 0.22))
                    .with_width(1.0),
            );
            let ago = self.seconds * (4 - i) / 4;
            let label = if ago == 0 {
                "сейчас".into()
            } else if ago >= 60 {
                format!("-{}м", ago / 60)
            } else {
                format!("-{ago}с")
            };
            f.fill_text(Text {
                content: label,
                position: Point::new((x - 15.0).min(right - 35.0), bottom + 12.0),
                color: MUTED,
                size: 11.0.into(),
                ..Default::default()
            });
        }
        let point = |s: &Sample, value: f64| {
            Point::new(
                left + ((s.time - start) / self.seconds as f64) as f32 * width,
                bottom - (value * factor / ceiling) as f32 * height,
            )
        };
        for (receive, color) in [(true, TEAL), (false, PURPLE)] {
            let path = Path::new(|b| {
                let mut previous = None;
                for s in &samples {
                    let p = point(s, if receive { s.rx } else { s.tx });
                    if previous.is_none_or(|last: f64| s.time - last > 5.0) {
                        b.move_to(p);
                    } else {
                        b.line_to(p);
                    }
                    previous = Some(s.time);
                }
            });
            f.stroke(&path, Stroke::default().with_color(color).with_width(2.0));
        }
        for s in samples.iter().filter(|s| s.event) {
            let x = point(s, 0.0).x;
            f.fill(
                &Path::circle(Point::new(x, top - 8.0), 2.5),
                Color::from_rgb(0.97, 0.74, 0.38),
            );
        }
        f.fill_text(Text {
            content: unit.into(),
            position: Point::new(0.0, 17.0),
            color: MUTED,
            size: 11.0.into(),
            ..Default::default()
        });
        if samples.is_empty() {
            f.fill_text(Text {
                content: "Нет данных о трафике точки доступа".into(),
                position: Point::new(left + 12.0, top + height / 2.0 - 8.0),
                color: MUTED,
                size: 14.0.into(),
                ..Default::default()
            });
        } else if let Some(cursor) = cursor
            .position_in(bounds)
            .filter(|p| p.x >= left && p.x <= right)
        {
            let at = start + ((cursor.x - left) / width) as f64 * self.seconds as f64;
            if let Some(s) = samples
                .iter()
                .min_by(|a, b| (a.time - at).abs().total_cmp(&(b.time - at).abs()))
            {
                let x = point(s, 0.0).x;
                f.stroke(
                    &Path::line(Point::new(x, top), Point::new(x, bottom)),
                    Stroke::default().with_color(MUTED).with_width(1.0),
                );
                f.fill_text(Text {
                    content: format!(
                        "↓ {:.2}  ↑ {:.2} {}  ·  {:.0} с назад",
                        s.rx * factor,
                        s.tx * factor,
                        unit,
                        (self.now - s.time).max(0.0)
                    ),
                    position: Point::new(left + 10.0, 17.0),
                    color: Color::WHITE,
                    size: 12.0.into(),
                    ..Default::default()
                });
            }
        }
        vec![f.into_geometry()]
    }
}
pub struct Qr<'a>(pub &'a qrcode::QrCode);
impl<M> canvas::Program<M> for Qr<'_> {
    type State = ();
    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut f = Frame::new(renderer, bounds.size());
        f.fill_rectangle(Point::ORIGIN, bounds.size(), Color::WHITE);
        let n = self.0.width();
        let cell = (bounds.width.min(bounds.height) / (n + 8) as f32)
            .floor()
            .max(1.0);
        let offset = (
            (bounds.width - cell * n as f32) / 2.0,
            (bounds.height - cell * n as f32) / 2.0,
        );
        for y in 0..n {
            for x in 0..n {
                if self.0[(x, y)] == qrcode::Color::Dark {
                    f.fill_rectangle(
                        Point::new(offset.0 + x as f32 * cell, offset.1 + y as f32 * cell),
                        iced::Size::new(cell, cell),
                        Color::BLACK,
                    );
                }
            }
        }
        vec![f.into_geometry()]
    }
}
