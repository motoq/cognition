/*
 * Copyright 2026 Kurt Motekew
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */

//! Handles bookeeping of rotational motion performance characteristics

use nalgebra as na;

use cogs::phy_const;

const PER_NM: f64 = phy_const::DU_PER_M
                   *phy_const::DU_PER_M
                   *phy_const::SEC2_PER_TU2;
const PER_M2: f64 = phy_const::DU_PER_M*phy_const::DU_PER_M;

/// Indexing to apply torques about body axes
pub enum Torques {
    /// Torque about x-axis (roll)
    P,
    /// Torque about y-axis (pitch)
    Q,
    /// Torque about z-axis (yaw)
    R,
}
/// Internal mapping to control vector offset
impl Torques {
    fn offset(&self) -> usize {
        match self {
            Torques::P => 0,
            Torques::Q => 1,
            Torques::R => 2,
        }
    }
}

/// Inertia and torque parameters needed to generate angular acceleration.
/// Torques per-axis are output based on the currently stored value or a
/// requested torque (limited to max_torque per-axis) can be returned.
/// Per-axis "square" thrust model is of course naive...  Internally,
/// mass and thrust are stored in SI units but outputs are in computational
/// units of DU, TU, and MU for compatibility with the external equations
/// of motion.
///
/// # Author
///
/// Kurt Motekew  2026/12/05
///
pub struct Rotation {
    /// kilograms
    mass: f64,
    /// Inertia, kg-m^2
    jmat: na::SMatrix<f64, 3, 3>,
    /// Newton meter
    max_torque: f64,
    /// Amount by which to increment or decrement current
    /// torque level, Newton meter
    delta_torque: f64,
    /// Current torque tracked by this struct, Newton meter
    torque: na::Vector3::<f64>,
}

impl Default for Rotation {
    /// The default is a platform of 1 km in mass with no
    /// angular acceleration capability.
    fn default() -> Self {
        Self {
            mass: 1.0,
            jmat: na::SMatrix::<f64, 3, 3>::identity(),
            max_torque: 0.0,
            delta_torque: 0.0,
            torque: na::Vector3::<f64>::zeros(),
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
        jmat: na::SMatrix<f64, 3, 3>,
        max_torque: f64,
        delta_torque: f64,
        torque: na::Vector3::<f64>,
    ) -> Self {
        Self { mass, jmat, max_torque, delta_torque, torque }
    }
}

/// Public mutable accessor methods
impl Rotation {
    /// Increase torque by one delta, up to maximum allowable
    ///
    /// # Argument
    ///
    /// * axis  Axis about which to adjust torque
    ///
    pub fn increment_torque(&mut self, axis: Torques) {
        self.torque[axis.offset()] =
            (self.torque[axis.offset()] + self.delta_torque)
            .clamp(-self.max_torque, self.max_torque);
    }

    ///  Decrease torque by one delta, no lower than 0
    ///
    /// # Argument
    ///
    /// * axis  Axis about which to adjust torque
    ///
    pub fn decrement_torque(&mut self, axis: Torques) {
        self.torque[axis.offset()] =
            (self.torque[axis.offset()] - self.delta_torque)
            .clamp(-self.max_torque, self.max_torque);
    }

    /// Set torque to zero
    pub fn zero_torque(&mut self) {
        self.torque = na::Vector3::<f64>::zeros();
    }
}

/// Public immutable accessor methods
impl Rotation {
    /// # Return
    ///
    /// * The number of kg per mass unit, MU.  This is the normalizing
    ///   mass, also equal to the mass of the platform, kg
    ///
    pub fn kg_per_mu(&self) -> f64 {
        self.mass
    }

    pub fn inertia(&self) -> na::SMatrix<f64, 3, 3> {
        PER_M2*self.jmat/self.mass
    }

    /// Convert computational torque units of MU*DU^2/TU^2 to Newton-meters
    ///
    /// #Argument
    ///
    /// * torque  Torque, MU*DU^2/TU^2
    ///
    /// # Return
    ///
    /// * Input torque converted to N-m
    ///
    pub fn to_newton_meters(&self, torque: f64) -> f64 {
        torque*(self.mass/PER_NM)
    }

    /// Return the internal torque level adjusted accessor methods
    /// to this structure.
    ///
    /// # Return
    ///
    /// * Torque, MU*DU^2/TU^2
    ///
    pub fn stepper_torque(&self) ->  na::Vector3::<f64> {
        PER_NM*self.torque/self.mass
    }

    /// Returns the input torque limited to the range of zero and the
    /// maximum allowable torque about each axis.  Inputs and outputs
    /// are in computational units.
    ///
    /// # Return
    ///
    /// * Torque based on requested level limited to maximum allowable,
    ///   MU*DU^2/TU^2
    ///
    pub fn clamped_torque(
        &self,
        torque: &na::Vector3::<f64>
    ) ->  na::Vector3::<f64> {
        let mut ctorque: na::Vector3::<f64> = Default::default();
        ctorque[0] = PER_NM*torque[0].clamp(-self.max_torque, self.max_torque)/self.mass;
        ctorque[1] = PER_NM*torque[1].clamp(-self.max_torque, self.max_torque)/self.mass;
        ctorque[2] = PER_NM*torque[2].clamp(-self.max_torque, self.max_torque)/self.mass;
        ctorque
    }
}
