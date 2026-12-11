/*
 * Copyright 2026 Kurt Motekew
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */

//! Differential equations for orbital motion.  Only central body gravity
//! models are currently incorporated (no 3rd body, SRP, drag, etc) along
//! with an external control vector.
//!
//! # Author
//!
//! *  Kurt Motekew  2026/07/20  Initial

use std::rc::Rc;
use std::cell::RefCell;

use nalgebra as na;

use crate::mth_ode::Ode;
use crate::dyn_gravity::Gravity;

/// Accelerations acting on the body
pub struct OrbiterControl {
    pub f: na::Vector3::<f64>,
    pub t: na::Vector3::<f64>,
}

impl Default for OrbiterControl {
    fn default() -> Self {
        Self {
            f: na::Vector3::<f64>::zeros(),
            t: na::Vector3::<f64>::zeros(),
        }
    }
}

/// Contains the model of the equations of motion (EOM)
pub struct OrbiterDeq {
    /// Central gravity model
    grav: Box<dyn Gravity>,
    control: Rc<RefCell<OrbiterControl>>,
    mass_inv: f64,
    jmat: na::SMatrix<f64, 3, 3>,
    jmat_inv: na::SMatrix<f64, 3, 3>,
}

impl OrbiterDeq {
    /// Initialize EOM with a central body gravity model
    ///
    /// # Argument
    ///
    /// * grav  Gravity model
    ///
    /// # Return
    ///
    /// * Struct capable of satisfying Ode trait
    ///
    pub fn new(
        grav: Box<dyn Gravity>,
        control: &Rc<RefCell<OrbiterControl>>,
        mass: f64,
        jmat: na::SMatrix<f64, 3, 3>,
    ) -> Option<Self> {
        let jmat_inv = jmat.try_inverse()?;
        Some(Self {
            grav,
            control: control.clone(),
            mass_inv: 1.0/mass,
            jmat: jmat,
            jmat_inv: jmat_inv,
        })
    }
}

impl Ode<6> for OrbiterDeq {
    /// Given a state vector, return the time derivative
    ///
    /// # Arguments
    ///
    /// * tmt0  Time since simulation epoch, unused (not needed yet)
    /// * pv    state vector at time tmt0, position and velocity, units
    ///         dependent on gravity model used to initialize
    ///
    /// # Return
    ///
    /// * Time derivative of state vector (velocity and acceleration)
    ///   at tmt0, units consistent with pv
    ///
    fn xdot(
        &self,
        _tmt0: f64,
        pv: &na::SMatrix<f64, 6, 1>,
    ) -> na::SMatrix<f64, 6, 1> {
        let acc = self.grav.gravt(&pv.fixed_view::<3, 1>(0, 0).into());
        let cnt = self.control.borrow();
        let va = na::matrix![
            pv[3] ;
            pv[4] ;
            pv[5] ;
            acc[0] + self.mass_inv*cnt.f[0] ;
            acc[1] + self.mass_inv*cnt.f[1] ;
            acc[2] + self.mass_inv*cnt.f[2]];
        va
    }
}
