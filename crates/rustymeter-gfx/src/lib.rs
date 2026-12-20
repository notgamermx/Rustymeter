//! Rustymeter graphics engine backed by Direct2D, DirectWrite, WIC, and GDI layered surfaces.

pub mod bitmap;
pub mod canvas;
pub mod color;
pub mod shape;
pub mod svg;
pub mod text_format;

pub use bitmap::{Bitmap, ImageCache, ImageOptions};
pub use canvas::Canvas;
pub use color::{ColorF, Matrix3x2, PointF, RectF, SizeF};
pub use shape::{ShapeDef, ShapeFill, ShapeKind, ShapeStroke, parse_shape_def};
pub use svg::SvgDoc;
pub use text_format::{FontStyle, InlineSetting, StringAlign, StringEffect, TextFormat};
