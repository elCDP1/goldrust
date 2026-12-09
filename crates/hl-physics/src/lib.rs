//! Núcleo de la física de jugador de GoldSrc, portado de `pm_shared`.
//!
//! En esta primera unidad se portan las funciones puras que no dependen del
//! trazado contra el mundo: validación de velocidad, deslizamiento contra
//! planos, fricción, aceleración (suelo y aire), gravedad, límite de
//! bunny-jump, spline de agachado y roll de cámara. El movimiento completo
//! (`PM_FlyMove`, `PM_WalkMove`, ladders, agua) necesita el trait de trazado y
//! se añadirá en la siguiente unidad, reutilizando estas funciones.
//!
//! Referencias de comportamiento: `pm_shared.c` de hlsdk-portable y el
//! `pm_shared` de Xash3D FWGS. Los valores por defecto de `MoveVars` son los
//! de Half-Life 1 (`sv_gravity 800`, `sv_friction 4`, etc.).
//!
//! No se usa `unsafe` y no se altera ninguna mecánica: las fórmulas y el orden
//! de las operaciones reproducen el original, incluidos sus redondeos.

#![deny(unsafe_op_in_unsafe_fn)]

use hl_math::{Vec3, angle_vectors};

/// Umbral por debajo del cual una componente de velocidad se considera cero
/// (`STOP_EPSILON` en el original).
pub const STOP_EPSILON: f32 = 0.1;

/// Factor máximo de bunny-jump (`BUNNYJUMP_MAX_SPEED_FACTOR`).
pub const BUNNYJUMP_MAX_SPEED_FACTOR: f32 = 1.7;

/// Variables de movimiento (`movevars_t` en el original).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveVars {
    pub gravity: f32,
    pub friction: f32,
    pub edge_friction: f32,
    pub stop_speed: f32,
    pub accelerate: f32,
    pub air_accelerate: f32,
    pub max_velocity: f32,
    pub step_size: f32,
    pub bounce: f32,
    pub roll_angle: f32,
    pub roll_speed: f32,
    pub spectator_max_speed: f32,
    pub water_accelerate: f32,
    pub water_friction: f32,
}

impl Default for MoveVars {
    fn default() -> Self {
        Self {
            gravity: 800.0,
            friction: 4.0,
            edge_friction: 2.0,
            stop_speed: 100.0,
            accelerate: 10.0,
            air_accelerate: 10.0,
            max_velocity: 2000.0,
            step_size: 18.0,
            bounce: 1.0,
            roll_angle: 0.0,
            roll_speed: 200.0,
            spectator_max_speed: 500.0,
            water_accelerate: 10.0,
            water_friction: 1.0,
        }
    }
}

/// Resultado de `PM_ClipVelocity`: velocidad corregida y tipo de bloqueo.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClipResult {
    pub velocity: Vec3,
    /// La normal tenía componente Z positiva: se trata de un suelo.
    pub floor: bool,
    /// La normal no tenía componente Z: pared o escalón.
    pub wall: bool,
}

/// Informe de `PM_CheckVelocity` para poder registrar los mismos avisos que el
/// original sin imprimir desde la física.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CheckVelocityReport {
    pub nan_velocity: [bool; 3],
    pub nan_origin: [bool; 3],
    pub clamped: [bool; 3],
}

impl CheckVelocityReport {
    /// `true` si hubo que corregir algo.
    pub fn any(&self) -> bool {
        self.nan_velocity.iter().any(|v| *v)
            || self.nan_origin.iter().any(|v| *v)
            || self.clamped.iter().any(|v| *v)
    }
}

/// Limita la velocidad a `max_velocity` y sustituye NaN por cero, como
/// `PM_CheckVelocity`. Devuelve un informe para que el motor registre avisos.
pub fn check_velocity(
    velocity: &mut Vec3,
    origin: &mut Vec3,
    max_velocity: f32,
) -> CheckVelocityReport {
    let mut report = CheckVelocityReport::default();

    for i in 0..3 {
        if velocity[i].is_nan() {
            report.nan_velocity[i] = true;
            velocity[i] = 0.0;
        }
        if origin[i].is_nan() {
            report.nan_origin[i] = true;
            origin[i] = 0.0;
        }

        if velocity[i] > max_velocity {
            report.clamped[i] = true;
            velocity[i] = max_velocity;
        } else if velocity[i] < -max_velocity {
            report.clamped[i] = true;
            velocity[i] = -max_velocity;
        }
    }

    report
}

/// Desliza la velocidad contra un plano, como `PM_ClipVelocity`.
///
/// `overbounce` es el factor de rebote: 1.0 para deslizar sin rebote, y
/// `1.0 + bounce * (1 - friction)` en el caso de impacto contra pared.
pub fn clip_velocity(input: Vec3, normal: Vec3, overbounce: f32) -> ClipResult {
    let angle = normal.z;

    let mut floor = false;
    let mut wall = false;
    if angle > 0.0 {
        floor = true;
    }
    if angle == 0.0 {
        wall = true;
    }

    let backoff = input.dot(normal) * overbounce;
    let mut velocity = Vec3::ZERO;
    for i in 0..3 {
        let change = normal[i] * backoff;
        let value = input[i] - change;
        velocity[i] = if value > -STOP_EPSILON && value < STOP_EPSILON {
            0.0
        } else {
            value
        };
    }

    ClipResult {
        velocity,
        floor,
        wall,
    }
}

/// Parámetros de `PM_Friction`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrictionParams {
    pub on_ground: bool,
    pub frametime: f32,
    pub move_friction: f32,
    pub edge_friction: f32,
    pub stop_speed: f32,
    /// Multiplicador por jugador/trigger (`pmove->friction`).
    pub player_friction: f32,
    /// `trace.fraction` del sondeo de borde: 1.0 significa borde y activa
    /// `edge_friction`; cualquier otro valor usa la fricción normal.
    pub edge_trace_fraction: f32,
    /// Si es distinto de cero, estamos en un salto de agua y no hay fricción.
    pub water_jump_time: f32,
}

impl Default for FrictionParams {
    fn default() -> Self {
        let vars = MoveVars::default();
        Self {
            on_ground: true,
            frametime: 0.1,
            move_friction: vars.friction,
            edge_friction: vars.edge_friction,
            stop_speed: vars.stop_speed,
            player_friction: 1.0,
            edge_trace_fraction: 0.0,
            water_jump_time: 0.0,
        }
    }
}

/// Aplica fricción de suelo, como `PM_Friction`.
///
/// El trazado que decide si estamos en un borde se hace fuera; aquí se recibe
/// su `fraction` para que la función siga siendo pura y testeable.
pub fn friction(velocity: Vec3, params: &FrictionParams) -> Vec3 {
    if params.water_jump_time != 0.0 {
        return velocity;
    }

    let speed = velocity.length();
    if speed < 0.1 {
        return velocity;
    }

    let mut drop = 0.0;
    if params.on_ground {
        let mut friction_value = if params.edge_trace_fraction == 1.0 {
            params.move_friction * params.edge_friction
        } else {
            params.move_friction
        };
        friction_value *= params.player_friction;

        let control = if speed < params.stop_speed {
            params.stop_speed
        } else {
            speed
        };
        drop += control * friction_value * params.frametime;
    }

    let mut new_speed = speed - drop;
    if new_speed < 0.0 {
        new_speed = 0.0;
    }
    new_speed /= speed;

    Vec3::new(
        velocity.x * new_speed,
        velocity.y * new_speed,
        velocity.z * new_speed,
    )
}

/// Parámetros de `PM_Accelerate`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccelerateParams {
    pub accel: f32,
    pub frametime: f32,
    pub friction: f32,
    pub dead: bool,
    pub water_jump_time: f32,
}

impl Default for AccelerateParams {
    fn default() -> Self {
        let vars = MoveVars::default();
        Self {
            accel: vars.accelerate,
            frametime: 0.1,
            friction: 1.0,
            dead: false,
            water_jump_time: 0.0,
        }
    }
}

/// Aceleración en suelo, como `PM_Accelerate`.
pub fn accelerate(velocity: Vec3, wishdir: Vec3, wishspeed: f32, params: AccelerateParams) -> Vec3 {
    if params.dead || params.water_jump_time != 0.0 {
        return velocity;
    }

    let current_speed = velocity.dot(wishdir);
    let add_speed = wishspeed - current_speed;
    if add_speed <= 0.0 {
        return velocity;
    }

    let mut accel_speed = params.accel * params.frametime * wishspeed * params.friction;
    if accel_speed > add_speed {
        accel_speed = add_speed;
    }

    velocity + wishdir * accel_speed
}

/// Aceleración en aire, como `PM_AirAccelerate`.
///
/// El límite de 30 unidades del original es intencionado: es lo que hace
/// posible el air-strafing y forma parte de la mecánica. No se toca.
pub fn air_accelerate(
    velocity: Vec3,
    wishdir: Vec3,
    wishspeed: f32,
    params: AccelerateParams,
) -> Vec3 {
    if params.dead || params.water_jump_time != 0.0 {
        return velocity;
    }

    let wish_speed_capped = if wishspeed > 30.0 { 30.0 } else { wishspeed };
    let current_speed = velocity.dot(wishdir);
    let add_speed = wish_speed_capped - current_speed;
    if add_speed <= 0.0 {
        return velocity;
    }

    let mut accel_speed = params.accel * wishspeed * params.frametime * params.friction;
    if accel_speed > add_speed {
        accel_speed = add_speed;
    }

    velocity + wishdir * accel_speed
}

/// Parámetros de gravedad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GravityParams {
    pub gravity: f32,
    pub ent_gravity: f32,
    pub frametime: f32,
    pub max_velocity: f32,
}

impl Default for GravityParams {
    fn default() -> Self {
        let vars = MoveVars::default();
        Self {
            gravity: vars.gravity,
            ent_gravity: 1.0,
            frametime: 0.1,
            max_velocity: vars.max_velocity,
        }
    }
}

/// Resultado de aplicar gravedad: velocidad y basevelocity Z consumida.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GravityResult {
    pub velocity: Vec3,
    pub base_velocity_z: f32,
}

/// Aplica gravedad completa, como `PM_AddGravity`.
pub fn add_gravity(velocity: Vec3, base_velocity_z: f32, params: &GravityParams) -> GravityResult {
    let mut velocity = velocity;
    velocity.z -= params.ent_gravity * params.gravity * params.frametime;
    velocity.z += base_velocity_z * params.frametime;

    let mut origin = Vec3::ZERO;
    let _ = check_velocity(&mut velocity, &mut origin, params.max_velocity);

    GravityResult {
        velocity,
        base_velocity_z: 0.0,
    }
}

/// Aplica media gravedad al principio del movimiento, como
/// `PM_AddCorrectGravity`. El 0.5 es del original y no es un error.
pub fn add_correct_gravity(
    velocity: Vec3,
    base_velocity_z: f32,
    params: &GravityParams,
) -> GravityResult {
    let mut velocity = velocity;
    velocity.z -= params.ent_gravity * params.gravity * 0.5 * params.frametime;
    velocity.z += base_velocity_z * params.frametime;

    let mut origin = Vec3::ZERO;
    let _ = check_velocity(&mut velocity, &mut origin, params.max_velocity);

    GravityResult {
        velocity,
        base_velocity_z: 0.0,
    }
}

/// Aplica la otra media gravedad al final del movimiento, como
/// `PM_FixupGravityVelocity`.
pub fn fixup_gravity_velocity(velocity: Vec3, params: &GravityParams) -> Vec3 {
    let mut velocity = velocity;
    velocity.z -= params.ent_gravity * params.gravity * params.frametime * 0.5;

    let mut origin = Vec3::ZERO;
    let _ = check_velocity(&mut velocity, &mut origin, params.max_velocity);
    velocity
}

/// Limita la velocidad de bunny-jump, como `PM_PreventMegaBunnyJumping`.
///
/// Es una mecánica del original: se reproduce tal cual.
pub fn prevent_mega_bunny_jumping(velocity: Vec3, maxspeed: f32) -> Vec3 {
    let max_scaled_speed = BUNNYJUMP_MAX_SPEED_FACTOR * maxspeed;
    if max_scaled_speed <= 0.0 {
        return velocity;
    }

    let speed = velocity.length();
    if speed <= max_scaled_speed {
        return velocity;
    }

    let fraction = (max_scaled_speed / speed) * 0.65;
    velocity * fraction
}

/// Curva de suavizado usada por el agachado, como `PM_SplineFraction`.
pub fn spline_fraction(value: f32, scale: f32) -> f32 {
    let value = scale * value;
    let value_squared = value * value;
    3.0 * value_squared - 2.0 * value_squared * value
}

/// Roll de cámara, como `PM_CalcRoll`.
pub fn calc_roll(angles: Vec3, velocity: Vec3, rollangle: f32, rollspeed: f32) -> f32 {
    let right = angle_vectors(angles).right;
    let side = velocity.dot(right);
    let sign = if side < 0.0 { -1.0 } else { 1.0 };
    let side = side.abs();

    let value = rollangle;
    let side = if side < rollspeed {
        side * value / rollspeed
    } else {
        value
    };

    side * sign
}

/// Reduce el punch angle, como `PM_DropPunchAngle`.
pub fn drop_punch_angle(punchangle: Vec3, frametime: f32) -> Vec3 {
    let (direction, mut len) = punchangle.normalize();
    len -= (10.0 + len * 0.5) * frametime;
    len = if len > 0.0 { len } else { 0.0 };
    direction * len
}

/// `MOVETYPE_WALK` del motor.
pub const MOVETYPE_WALK: i32 = 3;

/// `MAX_CLIP_PLANES` del original.
pub const MAX_CLIP_PLANES: usize = 5;

/// `PM_NORMAL`: trazado ordinario contra el mundo y las entidades sólidas.
pub const PM_NORMAL: i32 = 0x0000_0000;

/// Resultado de un trazado de jugador (`pmtrace_t` en el original).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TraceResult {
    /// El trazado empezó y terminó dentro de un sólido.
    pub all_solid: bool,
    /// El punto de partida estaba dentro de un sólido.
    pub start_solid: bool,
    /// Fracción del recorrido completada, en `[0, 1]`.
    pub fraction: f32,
    /// Posición final del trazado.
    pub end_pos: Vec3,
    /// Normal del plano golpeado.
    pub plane_normal: Vec3,
    /// Grupo de impacto (solo modelos de estudio).
    pub hit_group: i32,
    /// Índice de la entidad golpeada, `-1` si es el mundo.
    pub ent: i32,
    /// Velocidad de impacto que se guarda al añadir el toque.
    pub delta_velocity: Vec3,
}

impl Default for TraceResult {
    fn default() -> Self {
        Self {
            all_solid: false,
            start_solid: false,
            fraction: 1.0,
            end_pos: Vec3::ZERO,
            plane_normal: Vec3::ZERO,
            hit_group: 0,
            ent: -1,
            delta_velocity: Vec3::ZERO,
        }
    }
}

/// Fuente de trazados contra el mundo y las entidades.
///
/// En el original estas operaciones viven en `playermove_t`; separarlas en un
/// trait permite probar la física sin motor y sustituir el trazado real por
/// uno de prueba.
pub trait TraceWorld {
    /// Equivalente a `PM_PlayerTrace(start, end, flags, ignore_ent)`.
    fn player_trace(&mut self, start: Vec3, end: Vec3, flags: i32, ignore_ent: i32) -> TraceResult;
}

/// Estado mutable de `PM_FlyMove`.
pub struct FlyMoveState<'a> {
    pub origin: Vec3,
    pub velocity: Vec3,
    pub frametime: f32,
    /// `movetype` del jugador.
    pub movetype: i32,
    /// `true` si `onground != -1`.
    pub on_ground: bool,
    /// Multiplicador de fricción del jugador (`pmove->friction`), no la
    /// fricción global de `movevars`.
    pub player_friction: f32,
    /// Rebote global (`movevars.bounce`).
    pub bounce: f32,
    /// Lista de toques, con deduplicación por entidad.
    pub touched: &'a mut Vec<TraceResult>,
}

/// Resultado de `PM_FlyMove`: estado actualizado y máscara de bloqueo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlyMoveResult {
    pub origin: Vec3,
    pub velocity: Vec3,
    /// `1` = suelo, `2` = pared/escalón; pueden combinarse.
    pub blocked: i32,
}

/// Añade un toque si la entidad no estaba ya en la lista, como
/// `PM_AddToTouched`.
pub fn add_to_touched(
    touched: &mut Vec<TraceResult>,
    mut trace: TraceResult,
    impact_velocity: Vec3,
) -> bool {
    if touched.iter().any(|t| t.ent == trace.ent) {
        return false;
    }

    trace.delta_velocity = impact_velocity;
    touched.push(trace);
    true
}

/// Movimiento sólido con deslizamiento por múltiples planos, como
/// `PM_FlyMove`.
///
/// Reproduce el orden de operaciones del original, incluidos los cuatro
/// rebotes máximos, el caso especial de un único plano en `MOVETYPE_WALK` y la
/// parada en aristas. No modifica mecánicas.
pub fn fly_move(state: &mut FlyMoveState<'_>, world: &mut impl TraceWorld) -> FlyMoveResult {
    let numbumps = 4;
    let mut blocked = 0;
    let mut numplanes = 0usize;
    let mut planes = [Vec3::ZERO; MAX_CLIP_PLANES];

    let mut original_velocity = state.velocity;
    let primal_velocity = state.velocity;
    let mut velocity = state.velocity;

    let mut all_fraction = 0.0;
    let mut time_left = state.frametime;

    for _ in 0..numbumps {
        if velocity.x == 0.0 && velocity.y == 0.0 && velocity.z == 0.0 {
            break;
        }

        let end = Vec3::new(
            state.origin.x + time_left * velocity.x,
            state.origin.y + time_left * velocity.y,
            state.origin.z + time_left * velocity.z,
        );

        let trace = world.player_trace(state.origin, end, PM_NORMAL, -1);
        all_fraction += trace.fraction;

        if trace.all_solid {
            velocity = Vec3::ZERO;
            state.velocity = velocity;
            return FlyMoveResult {
                origin: state.origin,
                velocity,
                blocked: 4,
            };
        }

        if trace.fraction > 0.0 {
            state.origin = trace.end_pos;
            original_velocity = velocity;
            numplanes = 0;
        }

        if trace.fraction == 1.0 {
            break;
        }

        add_to_touched(state.touched, trace, velocity);

        if trace.plane_normal.z > 0.7 {
            blocked |= 1;
        }
        if trace.plane_normal.z == 0.0 {
            blocked |= 2;
        }

        time_left -= time_left * trace.fraction;

        if numplanes >= MAX_CLIP_PLANES {
            velocity = Vec3::ZERO;
            break;
        }

        planes[numplanes] = trace.plane_normal;
        numplanes += 1;

        if numplanes == 1
            && state.movetype == MOVETYPE_WALK
            && (!state.on_ground || state.player_friction != 1.0)
        {
            let plane = planes[0];
            let new_velocity = if plane.z > 0.7 {
                clip_velocity(original_velocity, plane, 1.0).velocity
            } else {
                let overbounce = 1.0 + state.bounce * (1.0 - state.player_friction);
                clip_velocity(original_velocity, plane, overbounce).velocity
            };
            velocity = new_velocity;
            original_velocity = new_velocity;
        } else {
            // Busca un plano contra el que la velocidad no penetre.
            let mut clipped = None;
            for i in 0..numplanes {
                let candidate = clip_velocity(original_velocity, planes[i], 1.0).velocity;
                let mut ok = true;
                for (j, plane) in planes.iter().enumerate().take(numplanes) {
                    if j != i && candidate.dot(*plane) < 0.0 {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    clipped = Some(candidate);
                    break;
                }
            }

            match clipped {
                Some(candidate) => velocity = candidate,
                None => {
                    if numplanes != 2 {
                        velocity = Vec3::ZERO;
                        break;
                    }
                    let dir = planes[0].cross(planes[1]);
                    let d = dir.dot(velocity);
                    velocity = dir * d;
                }
            }

            if velocity.dot(primal_velocity) <= 0.0 {
                velocity = Vec3::ZERO;
                break;
            }
        }
    }

    if all_fraction == 0.0 {
        velocity = Vec3::ZERO;
    }

    state.velocity = velocity;
    FlyMoveResult {
        origin: state.origin,
        velocity,
        blocked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1.0e-4;

    fn assert_vec(actual: Vec3, expected: Vec3) {
        assert!(
            (actual - expected).length() < EPS,
            "actual={actual:?} expected={expected:?}"
        );
    }

    #[test]
    fn clip_velocity_floor_removes_downward_component() {
        let result = clip_velocity(Vec3::new(10.0, 0.0, -10.0), Vec3::new(0.0, 0.0, 1.0), 1.0);
        assert_vec(result.velocity, Vec3::new(10.0, 0.0, 0.0));
        assert!(result.floor);
        assert!(!result.wall);
    }

    #[test]
    fn clip_velocity_wall_removes_into_wall_component() {
        let result = clip_velocity(Vec3::new(10.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), 1.0);
        assert_vec(result.velocity, Vec3::ZERO);
        assert!(!result.floor);
        assert!(result.wall);
    }

    #[test]
    fn clip_velocity_zeroes_tiny_components() {
        let result = clip_velocity(Vec3::new(0.05, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), 1.0);
        assert_vec(result.velocity, Vec3::ZERO);
    }

    #[test]
    fn check_velocity_replaces_nan_and_clamps() {
        let mut velocity = Vec3::new(f32::NAN, 5000.0, -5000.0);
        let mut origin = Vec3::new(0.0, f32::NAN, 0.0);
        let report = check_velocity(&mut velocity, &mut origin, 2000.0);

        assert_vec(velocity, Vec3::new(0.0, 2000.0, -2000.0));
        assert_vec(origin, Vec3::ZERO);
        assert!(report.nan_velocity[0]);
        assert!(report.nan_origin[1]);
        assert!(report.clamped[1]);
        assert!(report.clamped[2]);
        assert!(report.any());
    }

    #[test]
    fn accelerate_ground_caps_at_addspeed() {
        let velocity = Vec3::ZERO;
        let params = AccelerateParams {
            accel: 10.0,
            frametime: 0.1,
            friction: 1.0,
            dead: false,
            water_jump_time: 0.0,
        };
        let result = accelerate(velocity, Vec3::new(1.0, 0.0, 0.0), 320.0, params);
        assert_vec(result, Vec3::new(320.0, 0.0, 0.0));
    }

    #[test]
    fn accelerate_does_nothing_when_dead_or_waterjumping() {
        let velocity = Vec3::new(10.0, 0.0, 0.0);

        let dead = AccelerateParams {
            dead: true,
            ..AccelerateParams::default()
        };
        assert_vec(
            accelerate(velocity, Vec3::new(1.0, 0.0, 0.0), 320.0, dead),
            velocity,
        );

        let waterjump = AccelerateParams {
            water_jump_time: 100.0,
            ..AccelerateParams::default()
        };
        assert_vec(
            accelerate(velocity, Vec3::new(1.0, 0.0, 0.0), 320.0, waterjump),
            velocity,
        );
    }

    #[test]
    fn air_accelerate_caps_wishspeed_at_thirty() {
        let params = AccelerateParams {
            accel: 10.0,
            frametime: 0.1,
            friction: 1.0,
            dead: false,
            water_jump_time: 0.0,
        };
        let result = air_accelerate(Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 320.0, params);
        assert_vec(result, Vec3::new(30.0, 0.0, 0.0));
    }

    #[test]
    fn friction_on_ground_slows_velocity() {
        let params = FrictionParams {
            on_ground: true,
            frametime: 0.1,
            move_friction: 4.0,
            edge_friction: 2.0,
            stop_speed: 100.0,
            player_friction: 1.0,
            edge_trace_fraction: 0.0,
            water_jump_time: 0.0,
        };
        let result = friction(Vec3::new(100.0, 0.0, 0.0), &params);
        assert_vec(result, Vec3::new(60.0, 0.0, 0.0));
    }

    #[test]
    fn friction_at_edge_uses_edge_friction() {
        let params = FrictionParams {
            edge_trace_fraction: 1.0,
            ..FrictionParams::default()
        };
        let result = friction(Vec3::new(100.0, 0.0, 0.0), &params);
        assert_vec(result, Vec3::new(20.0, 0.0, 0.0));
    }

    #[test]
    fn friction_ignores_tiny_speed_and_waterjump() {
        let velocity = Vec3::new(0.05, 0.0, 0.0);
        assert_vec(friction(velocity, &FrictionParams::default()), velocity);

        let params = FrictionParams {
            water_jump_time: 200.0,
            ..FrictionParams::default()
        };
        let velocity = Vec3::new(100.0, 0.0, 0.0);
        assert_vec(friction(velocity, &params), velocity);
    }

    #[test]
    fn gravity_uses_half_steps() {
        let params = GravityParams::default();
        let velocity = Vec3::new(0.0, 0.0, 0.0);

        let full = add_gravity(velocity, 0.0, &params);
        assert_vec(full.velocity, Vec3::new(0.0, 0.0, -80.0));

        let first = add_correct_gravity(velocity, 0.0, &params);
        assert_vec(first.velocity, Vec3::new(0.0, 0.0, -40.0));

        let fixed = fixup_gravity_velocity(first.velocity, &params);
        assert_vec(fixed, Vec3::new(0.0, 0.0, -80.0));
    }

    #[test]
    fn bunny_jump_cap_matches_original_fraction() {
        let velocity = Vec3::new(1000.0, 0.0, 0.0);
        let result = prevent_mega_bunny_jumping(velocity, 320.0);
        let expected = (1.7 * 320.0 / 1000.0) * 0.65 * 1000.0;
        assert!((result.length() - expected).abs() < EPS);
    }

    #[test]
    fn spline_fraction_endpoints_and_midpoint() {
        assert!((spline_fraction(0.0, 2.5) - 0.0).abs() < EPS);
        assert!((spline_fraction(0.4, 2.5) - 1.0).abs() < EPS);
        let mid = spline_fraction(0.2, 2.5);
        assert!((mid - 0.5).abs() < EPS);
    }

    #[test]
    fn calc_roll_follows_right_vector_sign() {
        let roll = calc_roll(Vec3::ZERO, Vec3::new(0.0, -100.0, 0.0), 2.0, 100.0);
        assert!((roll - 2.0).abs() < EPS);

        let roll = calc_roll(Vec3::ZERO, Vec3::new(0.0, 100.0, 0.0), 2.0, 100.0);
        assert!((roll + 2.0).abs() < EPS);
    }

    #[test]
    fn drop_punch_angle_decays_linearly() {
        let result = drop_punch_angle(Vec3::new(10.0, 0.0, 0.0), 0.1);
        assert_vec(result, Vec3::new(8.5, 0.0, 0.0));
    }

    /// Mundo de prueba que devuelve siempre el mismo plano y fracción.
    struct PlaneWorld {
        normal: Vec3,
        fraction: f32,
        all_solid: bool,
        ent: i32,
    }

    impl PlaneWorld {
        fn empty() -> Self {
            Self {
                normal: Vec3::ZERO,
                fraction: 1.0,
                all_solid: false,
                ent: -1,
            }
        }

        fn plane(normal: Vec3, fraction: f32, ent: i32) -> Self {
            Self {
                normal,
                fraction,
                all_solid: false,
                ent,
            }
        }

        fn solid() -> Self {
            Self {
                normal: Vec3::ZERO,
                fraction: 0.0,
                all_solid: true,
                ent: -1,
            }
        }
    }

    impl TraceWorld for PlaneWorld {
        fn player_trace(
            &mut self,
            start: Vec3,
            end: Vec3,
            _flags: i32,
            _ignore_ent: i32,
        ) -> TraceResult {
            if self.all_solid {
                return TraceResult {
                    all_solid: true,
                    start_solid: true,
                    fraction: 0.0,
                    end_pos: start,
                    ent: self.ent,
                    ..TraceResult::default()
                };
            }

            if self.fraction >= 1.0 {
                return TraceResult {
                    fraction: 1.0,
                    end_pos: end,
                    ent: self.ent,
                    ..TraceResult::default()
                };
            }

            TraceResult {
                fraction: self.fraction,
                end_pos: start + (end - start) * self.fraction,
                plane_normal: self.normal,
                ent: self.ent,
                ..TraceResult::default()
            }
        }
    }

    #[test]
    fn fly_move_in_empty_space_travels_full_distance() {
        let mut world = PlaneWorld::empty();
        let mut touched = Vec::new();
        let mut state = FlyMoveState {
            origin: Vec3::ZERO,
            velocity: Vec3::new(100.0, 20.0, 0.0),
            frametime: 0.1,
            movetype: MOVETYPE_WALK,
            on_ground: true,
            player_friction: 1.0,
            bounce: 1.0,
            touched: &mut touched,
        };

        let result = fly_move(&mut state, &mut world);
        assert_vec(result.origin, Vec3::new(10.0, 2.0, 0.0));
        assert_vec(result.velocity, Vec3::new(100.0, 20.0, 0.0));
        assert_eq!(result.blocked, 0);
        assert!(touched.is_empty());
    }

    #[test]
    fn fly_move_stops_against_wall_and_registers_touch() {
        let mut world = PlaneWorld::plane(Vec3::new(1.0, 0.0, 0.0), 0.5, 1);
        let mut touched = Vec::new();
        let mut state = FlyMoveState {
            origin: Vec3::ZERO,
            velocity: Vec3::new(100.0, 0.0, 0.0),
            frametime: 0.1,
            movetype: MOVETYPE_WALK,
            on_ground: true,
            player_friction: 1.0,
            bounce: 1.0,
            touched: &mut touched,
        };

        let result = fly_move(&mut state, &mut world);
        assert_vec(result.origin, Vec3::new(5.0, 0.0, 0.0));
        assert_vec(result.velocity, Vec3::ZERO);
        assert_eq!(result.blocked, 2);
        assert_eq!(touched.len(), 1);
        assert_eq!(touched[0].ent, 1);
        assert_vec(touched[0].delta_velocity, Vec3::new(100.0, 0.0, 0.0));
    }

    #[test]
    fn fly_move_reports_floor_block_and_slides() {
        let mut world = PlaneWorld::plane(Vec3::new(0.0, 0.0, 1.0), 0.5, 1);
        let mut touched = Vec::new();
        let mut state = FlyMoveState {
            origin: Vec3::ZERO,
            velocity: Vec3::new(10.0, 0.0, -10.0),
            frametime: 0.1,
            movetype: MOVETYPE_WALK,
            on_ground: false,
            player_friction: 1.0,
            bounce: 1.0,
            touched: &mut touched,
        };

        let result = fly_move(&mut state, &mut world);
        assert_eq!(result.blocked & 1, 1);
        assert!((result.velocity.z - 0.0).abs() < EPS);
        assert!((result.velocity.x - 10.0).abs() < EPS);
    }

    #[test]
    fn fly_move_trapped_in_solid_returns_four() {
        let mut world = PlaneWorld::solid();
        let mut touched = Vec::new();
        let start = Vec3::new(64.0, 32.0, 16.0);
        let mut state = FlyMoveState {
            origin: start,
            velocity: Vec3::new(100.0, 0.0, 0.0),
            frametime: 0.1,
            movetype: MOVETYPE_WALK,
            on_ground: true,
            player_friction: 1.0,
            bounce: 1.0,
            touched: &mut touched,
        };

        let result = fly_move(&mut state, &mut world);
        assert_eq!(result.blocked, 4);
        assert_vec(result.origin, start);
        assert_vec(result.velocity, Vec3::ZERO);
        assert!(touched.is_empty());
    }

    #[test]
    fn add_to_touched_deduplicates_by_entity() {
        let mut touched = Vec::new();
        let trace = TraceResult {
            ent: 7,
            ..TraceResult::default()
        };

        assert!(add_to_touched(
            &mut touched,
            trace,
            Vec3::new(1.0, 0.0, 0.0)
        ));
        assert!(!add_to_touched(
            &mut touched,
            trace,
            Vec3::new(2.0, 0.0, 0.0)
        ));
        assert_eq!(touched.len(), 1);
        assert_vec(touched[0].delta_velocity, Vec3::new(1.0, 0.0, 0.0));
    }
}
