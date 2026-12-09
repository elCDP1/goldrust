//! Matemáticas con la semántica `float` del motor GoldSrc.
//!
//! Portado del comportamiento de `pm_math.c` / `mathlib` del HL SDK y de
//! Xash3D FWGS. Se usa `f32` en todas partes para conservar el redondeo del
//! original; no se usa `mul_add` ni fast-math. Las funciones que operan sobre
//! ángulos esperan `Vec3` con el orden del motor: `x = pitch`, `y = yaw`,
//! `z = roll`.
//!
//! Referencias de comportamiento (sin copiar código del decompilador):
//! - `AngleVectors` / `AngleVectorsTranspose`: base ortonormal a partir de
//!   pitch/yaw/roll, con el sentido de giro de GoldSrc.
//! - `AngleMatrix` / `AngleIMatrix`: la misma base en forma de matriz 3x4.
//! - `VectorAngles`: inversa aproximada de `AngleVectors`.
//!
//! Todas las funciones son puras y no contienen `unsafe`.

#![deny(unsafe_op_in_unsafe_fn)]

use core::ops::{Add, AddAssign, Index, IndexMut, Mul, Neg, Sub, SubAssign};

/// Índice de pitch dentro de un `Vec3` de ángulos.
pub const PITCH: usize = 0;
/// Índice de yaw dentro de un `Vec3` de ángulos.
pub const YAW: usize = 1;
/// Índice de roll dentro de un `Vec3` de ángulos.
pub const ROLL: usize = 2;

/// Factor de conversión usado por `anglemod` en el original.
const ANGLEMOD_SCALE: f32 = 65536.0 / 360.0;
/// Factor inverso usado por `anglemod` en el original.
const ANGLEMOD_INV_SCALE: f32 = 360.0 / 65536.0;

/// Vector de tres componentes `f32`, equivalente a `vec3_t` del motor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    /// Vector nulo.
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    /// Constructor constante.
    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    /// Construye desde un array en el orden `[x, y, z]`.
    #[inline]
    pub const fn from_array(v: [f32; 3]) -> Self {
        Self::new(v[0], v[1], v[2])
    }

    /// Devuelve `[x, y, z]`.
    #[inline]
    pub const fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    /// Producto escalar.
    #[inline]
    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Producto vectorial, en el mismo orden que `CrossProduct` del original.
    #[inline]
    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// Longitud euclídea.
    #[inline]
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// Longitud al cuadrado.
    #[inline]
    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }

    /// Distancia a otro vector.
    #[inline]
    pub fn distance(self, other: Self) -> f32 {
        (other - self).length()
    }

    /// Normaliza y devuelve `(vector, longitud_original)`.
    ///
    /// Si la longitud es cero, devuelve el vector sin tocar y longitud 0,
    /// igual que `VectorNormalize` del original.
    #[inline]
    pub fn normalize(self) -> (Self, f32) {
        let length = self.length();
        if length != 0.0 {
            let inv = 1.0 / length;
            (self * inv, length)
        } else {
            (self, 0.0)
        }
    }

    /// Multiplica por un escalar.
    #[inline]
    pub fn scale(self, scale: f32) -> Self {
        self * scale
    }

    /// `base + scale * direction`, equivalente a `VectorMA`.
    #[inline]
    pub fn vector_ma(base: Self, scale: f32, direction: Self) -> Self {
        Self::new(
            base.x + scale * direction.x,
            base.y + scale * direction.y,
            base.z + scale * direction.z,
        )
    }

    /// Invierte el signo de las tres componentes.
    #[inline]
    pub fn inverse(self) -> Self {
        -self
    }

    /// `true` si las tres componentes son finitas (ni NaN ni infinito).
    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// `true` si alguna componente es NaN.
    #[inline]
    pub fn has_nan(self) -> bool {
        self.x.is_nan() || self.y.is_nan() || self.z.is_nan()
    }

    /// Comparación exacta, como `VectorCompare` del original.
    #[inline]
    pub fn exact_eq(self, other: Self) -> bool {
        self.x == other.x && self.y == other.y && self.z == other.z
    }
}

impl Add for Vec3 {
    type Output = Self;

    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl AddAssign for Vec3 {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl Sub for Vec3 {
    type Output = Self;

    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl SubAssign for Vec3 {
    #[inline]
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;

    #[inline]
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

impl Neg for Vec3 {
    type Output = Self;

    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

impl Index<usize> for Vec3 {
    type Output = f32;

    #[inline]
    fn index(&self, index: usize) -> &f32 {
        match index {
            0 => &self.x,
            1 => &self.y,
            2 => &self.z,
            _ => panic!("indice de Vec3 fuera de rango: {index}"),
        }
    }
}

impl IndexMut<usize> for Vec3 {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut f32 {
        match index {
            0 => &mut self.x,
            1 => &mut self.y,
            2 => &mut self.z,
            _ => panic!("indice de Vec3 fuera de rango: {index}"),
        }
    }
}

/// Base ortonormal calculada a partir de ángulos (pitch, yaw, roll).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Basis {
    pub forward: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

/// Equivalente a `AngleVectors`: devuelve forward/right/up.
pub fn angle_vectors(angles: Vec3) -> Basis {
    let angle = angles[YAW] * (core::f32::consts::PI * 2.0 / 360.0);
    let sy = angle.sin();
    let cy = angle.cos();

    let angle = angles[PITCH] * (core::f32::consts::PI * 2.0 / 360.0);
    let sp = angle.sin();
    let cp = angle.cos();

    let angle = angles[ROLL] * (core::f32::consts::PI * 2.0 / 360.0);
    let sr = angle.sin();
    let cr = angle.cos();

    Basis {
        forward: Vec3::new(cp * cy, cp * sy, -sp),
        right: Vec3::new(
            -sr * sp * cy + -cr * -sy,
            -sr * sp * sy + -cr * cy,
            -sr * cp,
        ),
        up: Vec3::new(cr * sp * cy + -sr * -sy, cr * sp * sy + -sr * cy, cr * cp),
    }
}

/// Equivalente a `AngleVectorsTranspose`.
pub fn angle_vectors_transpose(angles: Vec3) -> Basis {
    let angle = angles[YAW] * (core::f32::consts::PI * 2.0 / 360.0);
    let sy = angle.sin();
    let cy = angle.cos();

    let angle = angles[PITCH] * (core::f32::consts::PI * 2.0 / 360.0);
    let sp = angle.sin();
    let cp = angle.cos();

    let angle = angles[ROLL] * (core::f32::consts::PI * 2.0 / 360.0);
    let sr = angle.sin();
    let cr = angle.cos();

    Basis {
        forward: Vec3::new(cp * cy, sr * sp * cy + cr * -sy, cr * sp * cy + -sr * -sy),
        right: Vec3::new(cp * sy, sr * sp * sy + cr * cy, cr * sp * sy + -sr * cy),
        up: Vec3::new(-sp, sr * cp, cr * cp),
    }
}

/// Matriz 3x4 en el orden del motor (nueve coeficientes y columna de
/// traslación).
pub type Matrix3x4 = [[f32; 4]; 3];

/// Equivalente a `AngleMatrix`.
///
/// Reproduce el orden de escritura del original: las **columnas** son
/// `(forward, -right, up)` y la cuarta columna es la traslación. El original
/// escribe `matrix[0][0]`, `matrix[1][0]`, `matrix[2][0]` para forward, así que
/// esta matriz es la transpuesta de `angle_imatrix`.
pub fn angle_matrix(angles: Vec3) -> Matrix3x4 {
    let angle = angles[YAW] * (core::f32::consts::PI * 2.0 / 360.0);
    let sy = angle.sin();
    let cy = angle.cos();

    let angle = angles[PITCH] * (core::f32::consts::PI * 2.0 / 360.0);
    let sp = angle.sin();
    let cp = angle.cos();

    let angle = angles[ROLL] * (core::f32::consts::PI * 2.0 / 360.0);
    let sr = angle.sin();
    let cr = angle.cos();

    [
        [
            cp * cy,
            sr * sp * cy + cr * -sy,
            cr * sp * cy + -sr * -sy,
            0.0,
        ],
        [
            cp * sy,
            sr * sp * sy + cr * cy,
            cr * sp * sy + -sr * cy,
            0.0,
        ],
        [-sp, sr * cp, cr * cp, 0.0],
    ]
}

/// Equivalente a `AngleIMatrix`.
///
/// Las **filas** son `(forward, -right, up)`, como en el original.
pub fn angle_imatrix(angles: Vec3) -> Matrix3x4 {
    let angle = angles[YAW] * (core::f32::consts::PI * 2.0 / 360.0);
    let sy = angle.sin();
    let cy = angle.cos();

    let angle = angles[PITCH] * (core::f32::consts::PI * 2.0 / 360.0);
    let sp = angle.sin();
    let cp = angle.cos();

    let angle = angles[ROLL] * (core::f32::consts::PI * 2.0 / 360.0);
    let sr = angle.sin();
    let cr = angle.cos();

    [
        [cp * cy, cp * sy, -sp, 0.0],
        [
            sr * sp * cy + cr * -sy,
            sr * sp * sy + cr * cy,
            sr * cp,
            0.0,
        ],
        [
            cr * sp * cy + -sr * -sy,
            cr * sp * sy + -sr * cy,
            cr * cp,
            0.0,
        ],
    ]
}

/// Equivalente a `VectorTransform`.
pub fn vector_transform(input: Vec3, matrix: Matrix3x4) -> Vec3 {
    Vec3::new(
        input.dot(Vec3::from_array([matrix[0][0], matrix[0][1], matrix[0][2]])) + matrix[0][3],
        input.dot(Vec3::from_array([matrix[1][0], matrix[1][1], matrix[1][2]])) + matrix[1][3],
        input.dot(Vec3::from_array([matrix[2][0], matrix[2][1], matrix[2][2]])) + matrix[2][3],
    )
}

/// Normaliza ángulos al rango [-180, 180], como `NormalizeAngles`.
pub fn normalize_angles(angles: &mut Vec3) {
    for i in 0..3 {
        if angles[i] > 180.0 {
            angles[i] -= 360.0;
        } else if angles[i] < -180.0 {
            angles[i] += 360.0;
        }
    }
}

/// Interpola ángulos normalizados, como `InterpolateAngles`.
pub fn interpolate_angles(start: Vec3, end: Vec3, frac: f32) -> Vec3 {
    let mut start = start;
    let mut end = end;
    normalize_angles(&mut start);
    normalize_angles(&mut end);

    let mut output = Vec3::ZERO;
    for i in 0..3 {
        let ang1 = start[i];
        let ang2 = end[i];
        let mut delta = ang2 - ang1;
        if delta > 180.0 {
            delta -= 360.0;
        } else if delta < -180.0 {
            delta += 360.0;
        }
        output[i] = ang1 + delta * frac;
    }

    normalize_angles(&mut output);
    output
}

/// Ángulo en grados entre dos vectores, como `AngleBetweenVectors`.
pub fn angle_between_vectors(v1: Vec3, v2: Vec3) -> f32 {
    let l1 = v1.length();
    let l2 = v2.length();
    if l1 == 0.0 || l2 == 0.0 {
        return 0.0;
    }

    let angle = (v1.dot(v2) / (l1 * l2)).acos();
    angle * 180.0 / core::f32::consts::PI
}

/// Equivalente a `VectorAngles`.
pub fn vector_angles(forward: Vec3) -> Vec3 {
    let (yaw, pitch);

    if forward.y == 0.0 && forward.x == 0.0 {
        yaw = 0.0;
        pitch = if forward.z > 0.0 { 90.0 } else { 270.0 };
    } else {
        let mut y = forward.y.atan2(forward.x) * 180.0 / core::f32::consts::PI;
        if y < 0.0 {
            y += 360.0;
        }
        yaw = y;

        let tmp = (forward.x * forward.x + forward.y * forward.y).sqrt();
        let mut p = forward.z.atan2(tmp) * 180.0 / core::f32::consts::PI;
        if p < 0.0 {
            p += 360.0;
        }
        pitch = p;
    }

    Vec3::new(pitch, yaw, 0.0)
}

/// Equivalente a `VectorMatrix`.
pub fn vector_matrix(forward: Vec3) -> (Vec3, Vec3) {
    if forward.x == 0.0 && forward.y == 0.0 {
        let right = Vec3::new(1.0, 0.0, 0.0);
        let up = Vec3::new(-forward.z, 0.0, 0.0);
        return (right, up);
    }

    let tmp = Vec3::new(0.0, 0.0, 1.0);
    let (right, _) = forward.cross(tmp).normalize();
    let (up, _) = right.cross(forward).normalize();
    (right, up)
}

/// Equivalente a `anglemod`.
pub fn anglemod(a: f32) -> f32 {
    ANGLEMOD_INV_SCALE * ((a * ANGLEMOD_SCALE) as i32 & 65535) as f32
}

/// Equivalente a `Q_log2`.
pub fn q_log2(mut val: u32) -> u32 {
    let mut answer = 0;
    while val >> 1 != 0 {
        val >>= 1;
        answer += 1;
    }
    answer
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1.0e-5;

    fn assert_vec(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < EPS,
            "actual={actual:?} expected={expected:?}"
        );
    }

    #[test]
    fn angle_vectors_identity_matches_goldsrc() {
        let basis = angle_vectors(Vec3::ZERO);
        assert_vec(basis.forward, Vec3::new(1.0, 0.0, 0.0));
        assert_vec(basis.right, Vec3::new(0.0, -1.0, 0.0));
        assert_vec(basis.up, Vec3::new(0.0, 0.0, 1.0));
    }

    #[test]
    fn angle_vectors_yaw_90() {
        let basis = angle_vectors(Vec3::new(0.0, 90.0, 0.0));
        assert_vec(basis.forward, Vec3::new(0.0, 1.0, 0.0));
        assert_vec(basis.right, Vec3::new(1.0, 0.0, 0.0));
        assert_vec(basis.up, Vec3::new(0.0, 0.0, 1.0));
    }

    #[test]
    fn angle_vectors_pitch_90_points_down() {
        let basis = angle_vectors(Vec3::new(90.0, 0.0, 0.0));
        assert_vec(basis.forward, Vec3::new(0.0, 0.0, -1.0));
        assert_vec(basis.right, Vec3::new(0.0, -1.0, 0.0));
        assert_vec(basis.up, Vec3::new(1.0, 0.0, 0.0));
    }

    #[test]
    fn angle_vectors_are_orthonormal() {
        let basis = angle_vectors(Vec3::new(13.0, -47.0, 22.0));
        assert!((basis.forward.length() - 1.0).abs() < EPS);
        assert!((basis.right.length() - 1.0).abs() < EPS);
        assert!((basis.up.length() - 1.0).abs() < EPS);
        assert!(basis.forward.dot(basis.right).abs() < EPS);
        assert!(basis.forward.dot(basis.up).abs() < EPS);
        assert!(basis.right.dot(basis.up).abs() < EPS);
    }

    #[test]
    fn angle_imatrix_rows_match_vectors() {
        let angles = Vec3::new(20.0, 35.0, 10.0);
        let basis = angle_vectors(angles);
        let matrix = angle_imatrix(angles);

        // En `AngleIMatrix` las filas son (forward, -right, up).
        assert_vec(
            Vec3::from_array([matrix[0][0], matrix[0][1], matrix[0][2]]),
            basis.forward,
        );
        assert_vec(
            Vec3::from_array([matrix[1][0], matrix[1][1], matrix[1][2]]),
            -basis.right,
        );
        assert_vec(
            Vec3::from_array([matrix[2][0], matrix[2][1], matrix[2][2]]),
            basis.up,
        );
    }

    #[test]
    fn angle_matrix_columns_match_vectors_and_is_transpose() {
        let angles = Vec3::new(20.0, 35.0, 10.0);
        let basis = angle_vectors(angles);
        let matrix = angle_matrix(angles);
        let inverse = angle_imatrix(angles);

        // En `AngleMatrix` las columnas son (forward, -right, up).
        assert_vec(
            Vec3::from_array([matrix[0][0], matrix[1][0], matrix[2][0]]),
            basis.forward,
        );
        assert_vec(
            Vec3::from_array([matrix[0][1], matrix[1][1], matrix[2][1]]),
            -basis.right,
        );
        assert_vec(
            Vec3::from_array([matrix[0][2], matrix[1][2], matrix[2][2]]),
            basis.up,
        );

        // `AngleMatrix` es la transpuesta de `AngleIMatrix`.
        for row in 0..3 {
            for col in 0..3 {
                assert_eq!(matrix[row][col], inverse[col][row]);
            }
        }
    }

    #[test]
    fn vector_angles_cardinal_directions() {
        assert_vec(
            vector_angles(Vec3::new(1.0, 0.0, 0.0)),
            Vec3::new(0.0, 0.0, 0.0),
        );
        assert_vec(
            vector_angles(Vec3::new(0.0, 1.0, 0.0)),
            Vec3::new(0.0, 90.0, 0.0),
        );
        assert_vec(
            vector_angles(Vec3::new(0.0, 0.0, 1.0)),
            Vec3::new(90.0, 0.0, 0.0),
        );
    }

    #[test]
    fn vector_angles_round_trip_without_pitch() {
        let original = Vec3::new(0.0, 123.0, 0.0);
        let forward = angle_vectors(original).forward;
        let recovered = vector_angles(forward);
        assert_vec(recovered, original);
    }

    #[test]
    fn vector_angles_reports_downward_pitch_as_345() {
        // `VectorAngles` devuelve pitch en [0, 360): mirar hacia abajo con
        // pitch 15 se expresa como 345, igual que en el original.
        let forward = angle_vectors(Vec3::new(15.0, 123.0, 0.0)).forward;
        let recovered = vector_angles(forward);
        assert_vec(recovered, Vec3::new(345.0, 123.0, 0.0));
    }

    #[test]
    fn normalize_and_interpolate_angles() {
        let mut angles = Vec3::new(190.0, -190.0, 540.0);
        normalize_angles(&mut angles);
        assert_vec(angles, Vec3::new(-170.0, 170.0, 180.0));

        let result =
            interpolate_angles(Vec3::new(170.0, 0.0, 0.0), Vec3::new(-170.0, 0.0, 0.0), 0.5);
        assert_vec(result, Vec3::new(180.0, 0.0, 0.0));
    }

    #[test]
    fn vector_math_helpers() {
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, 5.0, 6.0);

        assert!((a.dot(b) - 32.0).abs() < EPS);
        assert_vec(a.cross(b), Vec3::new(-3.0, 6.0, -3.0));
        assert!((a.length() - 14.0_f32.sqrt()).abs() < EPS);
        assert_vec(Vec3::vector_ma(a, 2.0, b), Vec3::new(9.0, 12.0, 15.0));

        let (normalized, length) = b.normalize();
        assert!((length - 77.0_f32.sqrt()).abs() < EPS);
        assert!((normalized.length() - 1.0).abs() < EPS);
    }

    #[test]
    fn vector_transform_applies_translation() {
        let matrix = [
            [1.0, 0.0, 0.0, 10.0],
            [0.0, 1.0, 0.0, 20.0],
            [0.0, 0.0, 1.0, 30.0],
        ];
        assert_vec(
            vector_transform(Vec3::new(1.0, 2.0, 3.0), matrix),
            Vec3::new(11.0, 22.0, 33.0),
        );
    }

    #[test]
    fn anglemod_wraps_like_original() {
        assert!((anglemod(0.0) - 0.0).abs() < EPS);
        assert!((anglemod(360.0) - 0.0).abs() < EPS);
        assert!((anglemod(-360.0) - 0.0).abs() < EPS);
        assert!((anglemod(180.0) - 180.0).abs() < 0.01);
    }

    #[test]
    fn q_log2_matches_integer_log() {
        assert_eq!(q_log2(0), 0);
        assert_eq!(q_log2(1), 0);
        assert_eq!(q_log2(2), 1);
        assert_eq!(q_log2(3), 1);
        assert_eq!(q_log2(255), 7);
        assert_eq!(q_log2(256), 8);
    }
}
