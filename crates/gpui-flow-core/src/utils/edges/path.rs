use std::fmt;

use crate::types::XYPosition;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathCommand {
    MoveTo(XYPosition),
    LineTo(XYPosition),
    QuadTo {
        control: XYPosition,
        to: XYPosition,
    },
    CubicTo {
        source_control: XYPosition,
        target_control: XYPosition,
        to: XYPosition,
    },
}

/// The path of an edge. The original returns it as an SVG string, which `to_string()` still does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path(pub Vec<PathCommand>);

impl Path {
    /// The path with all of its points moved, e.g. by an offset or a rotation.
    pub fn map(&self, f: impl Fn(XYPosition) -> XYPosition) -> Self {
        let commands = self.0.iter().map(|command| match *command {
            PathCommand::MoveTo(to) => PathCommand::MoveTo(f(to)),
            PathCommand::LineTo(to) => PathCommand::LineTo(f(to)),
            PathCommand::QuadTo { control, to } => PathCommand::QuadTo {
                control: f(control),
                to: f(to),
            },
            PathCommand::CubicTo {
                source_control,
                target_control,
                to,
            } => PathCommand::CubicTo {
                source_control: f(source_control),
                target_control: f(target_control),
                to: f(to),
            },
        });
        Self(commands.collect())
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, command) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }
            match command {
                PathCommand::MoveTo(to) => write!(f, "M{},{}", to.x, to.y)?,
                PathCommand::LineTo(to) => write!(f, "L{},{}", to.x, to.y)?,
                PathCommand::QuadTo { control, to } => {
                    write!(f, "Q{},{} {},{}", control.x, control.y, to.x, to.y)?;
                }
                PathCommand::CubicTo {
                    source_control: a,
                    target_control: b,
                    to,
                } => write!(f, "C{},{} {},{} {},{}", a.x, a.y, b.x, b.y, to.x, to.y)?,
            }
        }
        Ok(())
    }
}

/// `[path, labelX, labelY, offsetX, offsetY]` in the original.
#[derive(Clone, Debug, PartialEq)]
pub struct EdgePath {
    pub path: Path,
    /// Position to render a label for this edge at.
    pub label_x: f64,
    pub label_y: f64,
    /// Absolute difference between the source and the middle of the path.
    pub offset_x: f64,
    pub offset_y: f64,
}
