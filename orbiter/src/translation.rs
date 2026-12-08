/*
 * Copyright 2026 Kurt Motekew
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */

//! Handles bookeeping of manually applied translational motion propulsion
//! forces for a platform with a single simple thruster.  Force modeling is
//! based on simple minimum and maximum limits.

use cogs::phy_const;

const PER_N: f64 = phy_const::DU_PER_M*phy_const::SEC2_PER_TU2;

/// Mass and thrust parameters needed to generate acceleration.  Force
/// based on the current thrust level or a requested thrust level (limited to
/// max_thrust return values) can be returned.  Internally, mass and thrust
/// are stored in SI units but outputs are in computational units of DU, TU,
/// and MU for compatibility with the external equations of motion.
///
/// # Author
///
/// Kurt Motekew  2026/10/14
///
pub struct Translation {
    /// kilograms
    mass: f64,
    /// Newtons
    max_thrust: f64,
    /// Amount by which to increment or decrement current thrust level, Newtons
    delta_thrust: f64,
    /// Current thrust tracked by this struct, Newtons
    thrust: f64,
}

impl Default for Translation {
    /// The default is a platform of 1 km in mass with no thrusting capability.
    fn default() -> Self {
        Self {
            mass: 1.0,
            max_thrust: 0.0,
            delta_thrust: 0.0,
            thrust: 0.0,
        }
    }
}

impl Translation {
    /// Initialize with mass and thrust properties
    ///
    /// # Arguments
    ///
    /// * mass          Mass, kg
    /// * max_thrust    Maximum allowable thrust level, N
    /// * delta_thrust  Thrust increment/decrement when stepping internal
    ///                 thrust setting
    /// * thrust        Initial thrust level
    ///
    pub fn new(
        mass: f64,
        max_thrust: f64,
        delta_thrust: f64,
        thrust: f64,
    ) -> Self {
        Self { mass, max_thrust, delta_thrust, thrust }
    }
}

/// Public mutable accessor methods
impl Translation {
    /// Increase thrust by one delta, up to maximum allowable
    pub fn increment_thrust(&mut self) {
        self.thrust =
            (self.thrust + self.delta_thrust).clamp(0.0, self.max_thrust);
    }

    ///  Decrease thrust by one delta, no lower than 0
    pub fn decrement_thrust(&mut self) {
        self.thrust =
            (self.thrust - self.delta_thrust).clamp(0.0, self.max_thrust);
    }

    /// Set thrust to zero
    pub fn zero_thrust(&mut self) {
        self.thrust = 0.0;
    }
}

/// Public immutable accessor methods
impl Translation {
    /// # Return
    ///
    /// * The number of kg per mass unit, MU.  This is the normalizing
    ///   mass, also equal to the mass of the platform, kg
    ///
    pub fn kg_per_mu(&self) -> f64 {
        self.mass
    }

    /// Convert computational thrust units of MU*DU/TU^2 to Newtons
    ///
    /// #Argument
    ///
    /// * thrust  Thrust, MU*DU/TU^2
    ///
    /// # Return
    ///
    /// * Input thrust converted to N
    ///
    pub fn to_newtons(&self, thrust: f64) -> f64 {
        thrust*(self.mass/PER_N)
    }

    /// Returns the internal thrust level maintained by the
    /// increment_thrust and decrement_thrust methods.
    ///
    /// # Return
    ///
    /// * Thrust, MU*DU/TU^2
    ///
    pub fn stepper_thrust(&self) -> f64 {
        PER_N*self.thrust/self.mass
    }

    /// Returns the input thrust level limited to the range of
    /// zero and the maximum allowable thrust.  Inputs and outputs
    /// are computational units of DU and TU.
    ///
    /// # Input
    ///
    /// * thrust  Desired thrust, N
    ///
    /// # Return
    ///
    /// * Thrust based requested thrust level limited to maximum
    ///   allowable, MU*DU/TU^2
    ///
    pub fn clamped_thrust(&self, thrust: f64) -> f64 {
        let max_thrust = PER_N*self.max_thrust/self.mass;
        thrust.clamp(0.0, max_thrust)
    }
}
