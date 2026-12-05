/*
 * Copyright 2026 Kurt Motekew
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */

//! Handles bookeeping of rotational motion performance characteristics

use nalgebra as na;

/// Inertia and torque parameters needed to generate angular acceleration.
///
/// # Author
///
/// Kurt Motekew  2026/11/30
///
pub struct Rotation {
    /// kilograms
    mass: f64,
    /// Newton meter
    max_torque: f64,
    /// Amount by which to increment or decrement current
    /// torque level, Newton meter
    delta_torque: f64,
    /// Current torque tracked by this struct, Newton meter
    torque: f64,
}

impl Default for Rotation {
    /// The default is a platform of 1 km in mass with no
    /// angular acceleration capability.
    fn default() -> Self {
        Self {
            mass: 1.0,
            max_torque: 0.0,
            delta_torque: 0.0,
            torque: 0.0,
        }
    }
}

impl Rotation {
    /// Initialize with mass and torque properties
    ///
    /// # Arguments
    ///
    /// * mass          Mass, kg
    /// * max_torque    Maximum allowable torque level, N
    /// * delta_torque  Thrust increment/decrement when stepping internal
    ///                 torque setting
    /// * torque        Initial torque level
    ///
    pub fn new(
        mass: f64,
        max_torque: f64,
        delta_torque: f64,
        torque: f64,
    ) -> Self {
        Self { mass, max_torque, delta_torque, torque }
    }
}

/// Public mutable accessor methods
impl Rotation {
    /// Increase torque by one delta, up to maximum allowable
    ///
    pub fn increment_torque(&mut self) {
        self.torque =
            (self.torque + self.delta_torque).clamp(0.0, self.max_torque);
    }

    ///  Decrease torque by one delta, no lower than 0
    ///
    pub fn decrement_torque(&mut self) {
        self.torque =
            (self.torque - self.delta_torque).clamp(0.0, self.max_torque);
    }

    /// Set torque to zero
    pub fn zero_torque(&mut self) {
        self.torque = 0.0;
    }
}

/// Public immutable accessor methods
impl Rotation {
    /// # Return
    ///
    /// * Acceleration based on mass and current torque level, N
    ///
    pub fn stepper_accel(&mut self) -> f64 {
        self.torque/self.mass
    }

    /// # Return
    ///
    /// * Acceleration based on mass and requested torque level, N,
    ///   with torque bound by the maximum torque level.
    ///
    pub fn clamped_accel(&mut self, torque: f64) -> f64 {
        torque.clamp(0.0, self.max_torque)/self.mass
    }
}
