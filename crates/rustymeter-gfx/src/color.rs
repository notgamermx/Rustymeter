use rustymeter_common::string_parser::Color;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_F};
use windows::Foundation::Numerics::Matrix3x2 as WinMatrix3x2;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ColorF {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ColorF {
    pub const TRANSPARENT: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    pub const BLACK: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const WHITE: Self = Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };

    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_color(c: Color) -> Self {
        Self { r: c.r, g: c.g, b: c.b, a: c.a }
    }

    pub fn to_d2d(self) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r: self.r, g: self.g, b: self.b, a: self.a }
    }
}

impl From<Color> for ColorF {
    fn from(c: Color) -> Self {
        Self::from_color(c)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PointF {
    pub x: f32,
    pub y: f32,
}

impl PointF {
    pub const fn new(x: f32, y: f32) -> Self { Self { x, y } }
    pub fn to_d2d(self) -> D2D_POINT_2F { D2D_POINT_2F { x: self.x, y: self.y } }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SizeF {
    pub width: f32,
    pub height: f32,
}

impl SizeF {
    pub const fn new(width: f32, height: f32) -> Self { Self { width, height } }
    pub fn to_d2d(self) -> D2D_SIZE_F { D2D_SIZE_F { width: self.width, height: self.height } }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectF {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl RectF {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { left, top, right, bottom }
    }

    pub const fn xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { left: x, top: y, right: x + w, bottom: y + h }
    }

    pub fn width(&self) -> f32 { self.right - self.left }
    pub fn height(&self) -> f32 { self.bottom - self.top }

    pub fn to_d2d(self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.left, top: self.top, right: self.right, bottom: self.bottom }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Matrix3x2 {
    pub m11: f32,
    pub m12: f32,
    pub m21: f32,
    pub m22: f32,
    pub m31: f32,
    pub m32: f32,
}

impl Default for Matrix3x2 {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Matrix3x2 {
    pub const IDENTITY: Self = Self {
        m11: 1.0, m12: 0.0,
        m21: 0.0, m22: 1.0,
        m31: 0.0, m32: 0.0,
    };

    pub fn from_slice(v: &[f32]) -> Self {
        if v.len() >= 6 {
            Self { m11: v[0], m12: v[1], m21: v[2], m22: v[3], m31: v[4], m32: v[5] }
        } else {
            Self::IDENTITY
        }
    }

    pub fn translation(tx: f32, ty: f32) -> Self {
        Self { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: tx, m32: ty }
    }

    pub fn rotation_around(angle_deg: f32, cx: f32, cy: f32) -> Self {
        let r = angle_deg.to_radians();
        let (s, c) = r.sin_cos();
        Self {
            m11: c, m12: s,
            m21: -s, m22: c,
            m31: cx - cx * c + cy * s,
            m32: cy - cx * s - cy * c,
        }
    }

    pub fn mul(self, rhs: Self) -> Self {
        Self {
            m11: self.m11 * rhs.m11 + self.m12 * rhs.m21,
            m12: self.m11 * rhs.m12 + self.m12 * rhs.m22,
            m21: self.m21 * rhs.m11 + self.m22 * rhs.m21,
            m22: self.m21 * rhs.m12 + self.m22 * rhs.m22,
            m31: self.m31 * rhs.m11 + self.m32 * rhs.m21 + rhs.m31,
            m32: self.m31 * rhs.m12 + self.m32 * rhs.m22 + rhs.m32,
        }
    }

    pub fn to_d2d(self) -> WinMatrix3x2 {
        WinMatrix3x2 {
            M11: self.m11, M12: self.m12,
            M21: self.m21, M22: self.m22,
            M31: self.m31, M32: self.m32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_identity_and_rotation() {
        let r = Matrix3x2::rotation_around(90.0, 0.0, 0.0);
        assert!(r.m11.abs() < 1e-6);
        assert!((r.m12 - 1.0).abs() < 1e-6);
        assert_eq!(Matrix3x2::IDENTITY.mul(r), r);
    }
}
