/*
 * Copyright 2026 Kurt Motekew
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at http://mozilla.org/MPL/2.0/.
 */

use std::env;
use std::fs;
use std::process;

use std::rc::Rc;
use std::cell::RefCell;

use kiss3d::prelude::*;

use nalgebra as na;

use orbiter::f2i;
use orbiter::i2f;
use orbiter::OrbiterConfig;
use orbiter::orbiter_properties;
use orbiter::gravity_model;
use orbiter::gravity_model_type;
use orbiter::gx2inertial_rot;
use orbiter::add_sparky;
use orbiter::add_ref_point;
use orbiter::update_ref_point;
use orbiter::add_axes;
use orbiter::add_earth;
use orbiter::update_earth;
use orbiter::update_sparky;
use orbiter::attitude_string;
use orbiter::dynamics_on_event_handler;
use orbiter::dynamics_off_event_handler;

use orbiter::orbiter_6dof::Orbiter6Dof;

use cogs::utl_const::RAD_PER_DEG;
use cogs::utl_const::DEG_PER_RAD;
use cogs::phy_const;
use cogs::phy_const::DU;
use cogs::dyn_keplerian::KeplerianElement;
use cogs::dyn_keplerian::Keplerian;
use cogs::gds_ground_point::GeodeticElement;
use cogs::gds_ground_point::GroundPoint;
use cogs::mth_quaternion::Quaternion;

use cogs::dyn_orbiter_deq::OrbiterControl;
use cogs::dyn_orbiter_deq::OrbiterDeq;
use cogs::dyn_orbiter_rk4::OrbiterRk4;


#[kiss3d::main]
async fn main() {
    // Constants computed at runtime
    let sec_per_tu: f64 = phy_const::sec_per_tu();
    let tu_per_sec = 1.0/sec_per_tu;

    // If an argument is supplied, it is expected to be a valid
    // config file, otherwise, Sparky will display in static mode
    let args: Vec<String> = env::args().collect();
    println!("{} Arguments", args.len());
    if args.len() > 2 {
        println!("Correct use is: {} {}", &args[0], "<config_file>"); 
        println!("Omitting the config_file invokes static mode");
        process::exit(0);
    }
    // Dynamic or static mode
    let config: OrbiterConfig = if args.len() == 2 {
        let config = fs::read_to_string(&args[1])
            .expect(&("Error reading ".to_owned() + &args[1]));
        toml::from_str(&config).unwrap()
    } else {
        let mut config = OrbiterConfig::default();
        // Static mode requires minimal defaults
        config.name = "Sparky".to_string();
        config.dynamic = false;
        config.text_refresh = 0.5;
        config.model_scale = 1;
        // Gravity model not used but will be created,
        // so must be populated with a valid option
        config.gravity_model = "two_body".to_string();
        config
    };

    // Initial config
    println!("Flying {} in dynamic = {} mode with gravity model {}.",
        config.name,
        config.dynamic,
        config.gravity_model,
    );

    let (mut translation, mut rotation) = orbiter_properties(&config);

    // Integration step size, sec to TU
    let dt = config.dt*tu_per_sec;
    // Minimum step size considered when closing gaps
    let dt_eps = dt/100.0;
    // Speedup factor of runtime vs. simulation time
    let tfactor: f64 = config.tfactor;
    // Real-time update rate for text window outputs
    let txt_refresh_sec = config.text_refresh;
    // Orbit definition
    let oelmn: [(KeplerianElement, f64); 6] =
        [(KeplerianElement::A, config.orbit.semimajor_axis),
         (KeplerianElement::E, config.orbit.eccentricity),
         (KeplerianElement::I, RAD_PER_DEG*config.orbit.inclination),
         (KeplerianElement::O, RAD_PER_DEG*config.orbit.raan),
         (KeplerianElement::W, RAD_PER_DEG*config.orbit.arg_perigee),
         (KeplerianElement::V, RAD_PER_DEG*config.orbit.true_anomaly)];
    let kep_oe = if config.dynamic {
        Keplerian::try_from_oe(&oelmn).expect("Bad orbital elements")
    } else {
        Keplerian::default()
    };
    // Reference Point
    let rp_lla: [(GeodeticElement, f64); 3] = [
        (GeodeticElement::LAT, RAD_PER_DEG*config.ref_point_lat_lon_alt[0]),
        (GeodeticElement::LON, RAD_PER_DEG*config.ref_point_lat_lon_alt[1]),
        (GeodeticElement::ALT, RAD_PER_DEG*config.ref_point_lat_lon_alt[2]),
    ];
    let rp = GroundPoint::from_geodetic(
        &rp_lla,
        phy_const::RE,
        phy_const::FLAT
    );

    if config.dynamic {
        println!("One Time Unit is {} seconds", sec_per_tu);
        println!("Earth angular velocity: {} rad/TU", phy_const::we_rad_tu());
        println!(
            "Integration step size is {} sec and time factor is {}",
            config.dt, tfactor,
        );
        println!("Orbit Definition:\n{}", &kep_oe);
    }
    println!("Reference Point:\n  {}", rp);

      // Controls are force and torque in terms of DU, TU, and MU
      // (Canonical units for length and time, and normalized mass units)
    let control = Rc::new(RefCell::new(OrbiterControl::default()));
    let gmodel_type = gravity_model_type(&config.gravity_model.as_str())
        .expect(&("Config File Error:  ".to_owned() + &config.gravity_model));
    let eom = OrbiterDeq::new(
        gravity_model(gmodel_type),
        &control,
        phy_const::MU,
        rotation.inertia(),
    ).expect("Could not invert inertia tensor");
    let tmt0 = 0.0;
    let orbit = Box::new(OrbiterRk4::new(eom, dt, tmt0, kep_oe.cartesian()));
    let mut orbit = Orbiter6Dof::new(orbit);

    // GX related - define as f32
    const AXIS_LENGTH: f32 = 10.0;
    const NO_DNY_SF:   f32 = 0.025;

    let camera_offset = if config.dynamic {
        2.0*AXIS_LENGTH
    } else {
        NO_DNY_SF*2.0*AXIS_LENGTH
    };

    // Graphics window, etc.
    let mut gx_window = Some(Window::new("Orbiter").await);
    let mut gx_camera =
        OrbitCamera3d::new(Vec3::new(camera_offset, 0.0, camera_offset),
                           Vec3::new(0.0, 0.0, 0.0));
    let mut gx_scene = SceneNode3d::empty();
    gx_scene
        .add_light(Light::point(500.0))
        .set_position(Vec3::new(AXIS_LENGTH, AXIS_LENGTH, -AXIS_LENGTH));

    // Text window, etc.
    let mut txt_window = Some(Window::new("Orbiter Telemetry").await);
    let mut txt_camera = OrbitCamera3d::default();
    let mut txt_scene = SceneNode3d::empty();
    let font = Font::default();
    //let font = Font::new(std::path::Path::new("...")).unwrap();
    //let font =  std::sync::Arc::new(font);

    // A dynamic simulation will show the earth with axes
    // The static simulation will create a small non-textured
    // sphere that will be hidden by the orbiter.  The dummy
    // earth is created in this case simply to avoid complicating
    // logic with the need to check if the sim is dynamic or not.
    let mut axes = if config.dynamic {
        add_axes(&mut gx_scene, AXIS_LENGTH)
    } else {
        add_axes(&mut gx_scene, NO_DNY_SF*AXIS_LENGTH)
    };
    axes.rotate(gx2inertial_rot());
    let mut earth_node = add_earth(&mut gx_scene, &config, DU as f32);
    update_earth(&mut earth_node,  &i2f(0.0));

    let r_p_o_i = f2i(0.0)/rp.cartesian();
    let mut ref_point_node = add_ref_point(&mut gx_scene, DU as f32, &r_p_o_i);

    // The RBG spheres are references for the graphics environment
    // basis vectors (vs. the dynamics environment plotted with "arrows"
    gx_scene.add_sphere(0.1*DU as f32)
        .set_color(RED)
        .set_position(Vec3::new(AXIS_LENGTH, 0.0, 0.0));
    gx_scene.add_sphere(0.1*DU as f32)
        .set_color(GREEN)
        .set_position(Vec3::new(0.0, AXIS_LENGTH, 0.0));
    gx_scene.add_sphere(0.1*DU as f32)
        .set_color(BLUE)
        .set_position(Vec3::new(0.0, 0.0, AXIS_LENGTH));

    // Create spacecraft and set initial position based on mode
    let mut sparky_node = add_sparky(
        &mut gx_scene,
        &config,
        &kep_oe.cartesian().fixed_view::<3, 1>(0, 0).into(),
    );
    let r_s_o_i = if config.dynamic {
        kep_oe.position()
    } else {
        na::matrix![0.0 ; 0.0 ; 0.0]
    };
    let mut q_i2b = Quaternion::default();
    update_sparky(&mut sparky_node, &r_s_o_i, &q_i2b);

    //
    // Simulation and render loop
    //

    // Per-frame loop
    let epoch = std::time::Instant::now();
    // Track simulation time although physics works in TU
    let mut runtime_seconds: f64 = 0.0;
    // Text window update info - not based on integration step
    let mut last_runtime_txt_upd_sec: f64 = 0.0;
    let mut q_i2b_txt = q_i2b;
    let mut kep_oe_txt = kep_oe;
    // Simulation time for equations of motion
    let mut sim_time = tfactor*tu_per_sec*runtime_seconds;
    // Time of last integration step
    let mut last_sim_step_time: f64 = sim_time;
    // Position and velocity state vector updated with each loop
    let mut pv: na::SMatrix<f64, 6, 1> = na::SMatrix::repeat(0.0);
    // Continue simulation while graphics window is open
    while gx_window.is_some() {
        if let Some(window) = &mut gx_window {
            if !window.render_3d(&mut gx_scene, &mut gx_camera).await {
                gx_window = None;
                continue;
            }

            // Update attitude for static model - don't update time
            // and skip all dynamics
            if !config.dynamic {
                q_i2b = dynamics_off_event_handler(
                    &mut window.events(), &mut sparky_node, &q_i2b);
                if let Some(window) = &mut txt_window {
                    if !window.render_3d(
                        &mut txt_scene, &mut txt_camera).await {
                        txt_window = None;
                        continue;
                    }
                    let txt = format!("Inertial to Body:  {}",
                        attitude_string(&q_i2b));
                    window.draw_text(
                        &txt, Vec2::new(0.0, 20.0), 20.0, &font, WHITE);
                }
                continue;
            } else {
                dynamics_on_event_handler(
                    &mut window.events(),
                    &mut translation,
                    &mut rotation,
                );
                let mut cnt = control.borrow_mut();
                cnt.f[2] = translation.stepper_thrust();
                cnt.t = rotation.stepper_torque();
            }

            // Get time since epoch and convert to simulation time
            let now = std::time::Instant::now();
            runtime_seconds = now.duration_since(epoch).as_secs_f64();
            sim_time = tfactor*tu_per_sec*runtime_seconds;

            // Sim time does not require the EOM to catch up
            if dt > sim_time - last_sim_step_time {
                println!("Did not have to Integrate at {} seconds",
                    runtime_seconds);
                continue
            }

            // Update state through integration of EOM up to sim_time
            // Propagate by configured dt steps until time less than dt
            // remains.  Then close the gap
            let end_time = sim_time - dt;
            while last_sim_step_time < end_time {
                last_sim_step_time = orbit.propagate(dt, &mut pv);
            }
            let final_dt = sim_time - last_sim_step_time;
            if final_dt > dt_eps {
                last_sim_step_time = orbit.propagate(final_dt, &mut pv);
            }

            update_sparky(
                &mut sparky_node,
                &pv.fixed_view::<3, 1>(0, 0).into(),
                &q_i2b);
            update_earth(&mut earth_node,  &i2f(sim_time));
            let r_p_o_i = f2i(sim_time)/rp.cartesian();
            update_ref_point(&mut ref_point_node, &r_p_o_i);
    
            /*
            for event in window.events().iter() {
                match event.value {
                    WindowEvent::Key(button, Action::Press, _) => {
                        if button == Key::A {
                            q_i2b_rot = q_i2b_rot*
                                na::UnitQuaternion::<f64>::
                                    from_axis_angle(&khat, DANG);
                            let q_i2b = q_i2b_rot.conjugate();
                            update_sparky(&mut sparky, &q_i2b);
                        } else if button == Key::G {
                            q_i2b_rot = q_i2b_rot*
                                na::UnitQuaternion::<f64>::
                                    from_axis_angle(&khat, -DANG);
                            let q_i2b = q_i2b_rot.conjugate();
                            update_sparky(&mut sparky, &q_i2b);
                        } else if button == Key::E {
                            q_i2b_rot = q_i2b_rot*
                                na::UnitQuaternion::<f64>::
                                    from_axis_angle(&jhat, DANG);
                            let q_i2b = q_i2b_rot.conjugate();
                            update_sparky(&mut sparky, &q_i2b);
                        } else if button == Key::D {
                            q_i2b_rot = q_i2b_rot*
                                na::UnitQuaternion::<f64>::
                                    from_axis_angle(&jhat, -DANG);
                            let q_i2b = q_i2b_rot.conjugate();
                            update_sparky(&mut sparky, &q_i2b);
                        } else if button == Key::F {
                            q_i2b_rot = q_i2b_rot*
                                na::UnitQuaternion::<f64>::
                                    from_axis_angle(&ihat, DANG);
                            let q_i2b = q_i2b_rot.conjugate();
                            update_sparky(&mut sparky, &q_i2b);
                        } else if button == Key::S {
                            q_i2b_rot = q_i2b_rot*
                                na::UnitQuaternion::<f64>::
                                    from_axis_angle(&ihat, -DANG);
                            let q_i2b = q_i2b_rot.conjugate();
                            update_sparky(&mut sparky, &q_i2b);
                        }
                        //event.inhibited = true
                        // override default keyboard handler
                    }
                    _ => {}
                }
            }
            */
        }
        // If still active, update text window (this is dynamic mode)
        if let Some(window) = &mut txt_window {
            if !window.render_3d(&mut txt_scene, &mut txt_camera).await {
                txt_window = None;
                continue;
            }
            if runtime_seconds - last_runtime_txt_upd_sec > txt_refresh_sec {
                last_runtime_txt_upd_sec = runtime_seconds;
                q_i2b_txt = q_i2b;
                kep_oe_txt =
                    Keplerian::try_from_cart(&pv).expect("Bad State Vector");
            }
            // Vertical text size and displacement
            let dy: f32 = 20.0;
            let mut yloc = dy;
            // Sim time from epoch
            let txt = format!("Elapsed SimulationTime (TU): {:>8.3}",
                sim_time);
            window.draw_text(&txt, Vec2::ZERO, dy, &font, WHITE);
            yloc += dy;
            // Satellite state
            let txt = format!("Inertial to Body:  {}",
                              attitude_string(&q_i2b_txt));
            window.draw_text(&txt, Vec2::new(0.0, yloc), dy, &font, WHITE);
            yloc += dy;
            let txt = format!(
                "a: {:>1.3}    e: {:>1.4}    i: {:>2.3}    \
                 o: {:>3.3}    w: {:>3.3}    v: {:>3.3}",
                kep_oe_txt.orbital_element(KeplerianElement::A),
                kep_oe_txt.orbital_element(KeplerianElement::E),
                kep_oe_txt.orbital_element(KeplerianElement::I)*DEG_PER_RAD,
                kep_oe_txt.orbital_element(KeplerianElement::O)*DEG_PER_RAD,
                kep_oe_txt.orbital_element(KeplerianElement::W)*DEG_PER_RAD,
                kep_oe_txt.orbital_element(KeplerianElement::V)*DEG_PER_RAD);
            window.draw_text(&txt, Vec2::new(0.0, yloc), dy, &font, WHITE);
            // Thrust
            yloc += dy;
            {
                let cnt = control.borrow();
                let txt = format!(
                    "Thrust: {:>1.3} kN", 0.001*translation.to_newtons(cnt.f[2])
                );
                window.draw_text(&txt, Vec2::new(0.0, yloc), dy, &font, WHITE);
                yloc += dy;
                let txt = format!(
                    "Torque: ({:>1.3}, {:>1.3}, {:>1.3}) Nm",
                    rotation.to_newton_meters(cnt.t[0]),
                    rotation.to_newton_meters(cnt.t[1]),
                    rotation.to_newton_meters(cnt.t[2]),
                );
                window.draw_text(&txt, Vec2::new(0.0, yloc), dy, &font, WHITE);
            }
        }
    }
}

            //count += 1;
            //if count % 100 != 0 {
            //    continue;
            //}
    /*
    let argp: f64 = if evec[2] < 0.0 {
        std::f64::consts::TAU - tmp
    } else {
        tmp
    };
    */
