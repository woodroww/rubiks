use bevy::gltf::Gltf;
use bevy::prelude::*;
use bevy::window::WindowResolution;
use bevy_inspector_egui::{bevy_egui::EguiPlugin, quick::WorldInspectorPlugin};
use bevy_panorbit_camera::{PanOrbitCamera, PanOrbitCameraPlugin};
use bevy_tweening::{TweenAnim, Tween, AnimCompletedEvent, TweeningPlugin};
// new old
// TweenAnim Animator
// AnimCompletedEvent TweenComplete
use rotate_plane::RotatePlane;
use std::collections::{HashMap, VecDeque};

mod rotate_plane;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                resolution: WindowResolution::new(600, 600),
                title: "Cube this".to_string(),
                resizable: true,
                position: WindowPosition::At(IVec2::new(200, 200)),
                ..default()
            }),
            ..default()
        }))
        .add_plugins((
            PanOrbitCameraPlugin,
            TweeningPlugin,
            EguiPlugin::default(),
            WorldInspectorPlugin::new(),
            MeshPickingPlugin,
        ))
        .add_systems(Startup, (spawn_camera, load_gltf))
        .add_systems(
            Update,
            spawn_gltf_objects.run_if(in_state(AppState::AssetLoading)),
        )
        .add_systems(
            Update,
            (keyboard, animation_complete, check_moving)
                .chain()
                .run_if(in_state(AppState::Running)),
        )
        .add_systems(
            OnEnter(AppState::Running),
            (setup_cube, analyize_cube).chain(),
        )
        .insert_state(AppState::default())
        .insert_resource(AppData {
            moving_cubes: false,
            key_buffer: VecDeque::new(),
        })
        .run();
}

#[derive(Clone, Eq, PartialEq, Debug, Hash, Default, States)]
enum AppState {
    #[default]
    AssetLoading,
    Running,
}

#[derive(Component, Reflect, Default, Debug)]
#[reflect(Component)]
pub struct RubikCube {
    cube: u8,
    sub: Option<u8>,
    color: Option<Color>,
}

#[derive(Resource)]
struct RubikScene(Handle<Gltf>);

fn load_gltf(mut commands: Commands, asset_server: Res<AssetServer>) {
    let gltf = asset_server.load("rubik.glb");
    commands.insert_resource(RubikScene(gltf));
}

fn spawn_gltf_objects(
    mut commands: Commands,
    helmet_scene: Res<RubikScene>,
    gltf_assets: Res<Assets<Gltf>>,
    mut next_state: ResMut<NextState<AppState>>,
) {
    // Wait until the scene is loaded
    let Some(gltf) = gltf_assets.get(&helmet_scene.0) else {
        return;
    };
    // Spawns the first scene in the file
    commands.spawn(SceneRoot(gltf.scenes[0].clone()));
    next_state.set(AppState::Running);
}

fn analyize_cube(query: Query<(Entity, &RubikCube)>, mut commands: Commands) {
    let mut cube_map: HashMap<u8, u8> = HashMap::new();
    for (entity, cube) in query.iter() {
        let entry = cube_map.entry(cube.cube).or_insert(0);
        *entry += 1;
        commands.entity(entity).observe(cube_click);
    }
    info!("cube_map {:?}", cube_map);
}

fn cube_click(click: On<Pointer<Click>>, cubes: Query<&RubikCube>) {
    match cubes.get(click.entity) {
        Ok(cube) => {
            info!("cube clicked {:?}", cube);
        }
        Err(_) => {
            warn!("cube_click error");
        }
    }
}

fn setup_cube(
    mut commands: Commands,
    materials: Res<Assets<StandardMaterial>>,
    query: Query<(
        Entity,
        &mut Transform,
        &Name,
        Option<&MeshMaterial3d<StandardMaterial>>,
    )>,
) {
    for (entity, _trans, name, material) in query.iter() {
        if name.starts_with("Cube.") {
            let mut splitsies = name.split("Cube.");
            let _nothing_before = splitsies.next();
            let after_cube = splitsies.next().unwrap();
            if after_cube.contains(".") {
                // Cube.026.0
                match materials.get(material.unwrap()) {
                    Some(material) => {
                        let mut split_again = after_cube.split(".");
                        let cube_numbers = split_again.next().unwrap();
                        let cube = cube_numbers.parse::<u8>().unwrap();
                        let part_three = split_again.next().unwrap();
                        if !["Material", "Yellow", "Red", "Orange", "Blue", "White", "Green"].contains(&part_three) {
                            let sub = part_three.parse::<u8>().unwrap();
                            let color = RubikCube {
                                cube,
                                sub: Some(sub),
                                color: Some(material.base_color),
                            };
                            commands.entity(entity).insert(color);
                        }
                    }
                    None => {
                        warn!("no material");
                    }
                }
            } else {
                // Cube.026
                let cube = after_cube.parse::<u8>().unwrap();
                commands.entity(entity).insert(RubikCube {
                    cube,
                    sub: None,
                    color: None,
                });
            }
        }
    }
}

#[derive(Resource)]
struct AppData {
    moving_cubes: bool,
    key_buffer: VecDeque<KeyCode>,
}

fn check_moving(
    mut app_data: ResMut<AppData>,
    query: Query<Entity, (With<RubikCube>, With<TweenAnim>)>,
) {
    app_data.moving_cubes = query.iter().len() > 0
}

fn keyboard(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut app_data: ResMut<AppData>,
    mut query: Query<(Entity, &mut Transform, &RubikCube)>,
) {
    app_data.key_buffer.extend(keys.get_just_released());
    // cubes can't be moving when getting the plane locations
    if app_data.moving_cubes {
        return;
    }
    // get plane locations
    if let Some(press) = app_data.key_buffer.pop_front() {
        let mut z_planes: HashMap<i32, Vec<Entity>> = HashMap::new();
        let mut y_planes: HashMap<i32, Vec<Entity>> = HashMap::new();
        let mut x_planes: HashMap<i32, Vec<Entity>> = HashMap::new();
        for (entity, transform, cube) in &mut query {
            if cube.sub.is_none() {
                let entry = x_planes
                    .entry(transform.translation.x.round() as i32)
                    .or_default();
                entry.push(entity);
                let entry = y_planes
                    .entry(transform.translation.y.round() as i32)
                    .or_default();
                entry.push(entity);
                let entry = z_planes
                    .entry(transform.translation.z.round() as i32)
                    .or_default();
                entry.push(entity);
            }
        }

        let rotate_cubes = match press {
            KeyCode::KeyU => {
                //println!("left vertical plane counter clockwise");
                Some((Vec3::Z, z_planes.get(&-2)))
            }
            KeyCode::KeyI => {
                //println!("middle vertical plane counter clockwise");
                Some((Vec3::Z, z_planes.get(&0)))
            }
            KeyCode::KeyO => {
                //println!("right vertical plane counter clockwise");
                Some((Vec3::Z, z_planes.get(&2)))
            }
            KeyCode::KeyJ => {
                //println!("left vertical plane clockwise");
                Some((Vec3::NEG_Z, z_planes.get(&-2)))
            }
            KeyCode::KeyK => {
                //println!("middle vertical plane clockwise");
                Some((Vec3::NEG_Z, z_planes.get(&0)))
            }
            KeyCode::KeyL => {
                //println!("right vertical plane clockwise");
                Some((Vec3::NEG_Z, z_planes.get(&2)))
            }

            KeyCode::KeyW => {
                //println!("top plane clockwise");
                Some((Vec3::Y, y_planes.get(&2)))
            }
            KeyCode::KeyS => {
                //println!("middle horizontal plane clockwise");
                Some((Vec3::Y, y_planes.get(&0)))
            }
            KeyCode::KeyX => {
                //println!("bottom plane clockwise");
                Some((Vec3::Y, y_planes.get(&-2)))
            }

            KeyCode::KeyR => {
                //println!("top plane counter clockwise");
                Some((Vec3::NEG_Y, y_planes.get(&2)))
            }
            KeyCode::KeyF => {
                //println!("middle horizontal plane counter clockwise");
                Some((Vec3::NEG_Y, y_planes.get(&0)))
            }
            KeyCode::KeyV => {
                //println!("bottom plane counter clockwise");
                Some((Vec3::NEG_Y, y_planes.get(&-2)))
            }

            _ => None,
        };

        if let Some((axis, Some(cubes))) = rotate_cubes {
            //let mut i = 0;
            for cube in cubes {
                if let Some((_, trans, _)) = query.iter_mut().find(|(entity, _, _)| entity == cube)
                {
                    let rotate = Tween::new(
                        EaseFunction::Linear,
                        std::time::Duration::from_millis(200),
                        RotatePlane {
                            axis,
                            start: 0.0,
                            end: 90.0_f32.to_radians(),
                            org: *trans,
                        },
                    )
                    .with_cycle_completed_event(true);
                    //i += 1;
                    commands.entity(*cube).insert(TweenAnim::new(rotate));
                }
            }
        }
    }
}

fn animation_complete(mut reader: MessageReader<AnimCompletedEvent>, mut commands: Commands) {
    for ev in reader.read() {
        commands.entity(ev.anim_entity).remove::<TweenAnim>();
    }
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        // Note we're setting the initial position below with yaw, pitch, and radius, hence
        // we don't set transform on the camera.
        PanOrbitCamera {
            focus: Vec3::ZERO,
            button_orbit: MouseButton::Left,
            button_pan: MouseButton::Left,
            modifier_pan: Some(KeyCode::ShiftLeft),
            radius: Some(14.0),
            orbit_sensitivity: 0.5,
            ..default()
        },
        AmbientLight {
            color: Color::WHITE,
            brightness: 300.0,
            affects_lightmapped_meshes: true,
        },
    ));
}

/*
fn spawn_main_axis(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let length = 200.0;
    let width = 0.2;
    //let x = Cuboid::new(x_length, y_length, z_length);
    let x = Cuboid::new(length, width, width);
    let y = Cuboid::new(width, length, width);
    let z = Cuboid::new(width, width, length);

    let empty_transform = Transform::from_translation(Vec3::ZERO);
    let empty: Entity = commands
        .spawn_empty()
        .insert(empty_transform)
        .insert(Visibility::Visible)
        .insert(InheritedVisibility::default())
        .insert(Name::from("Main Axis"))
        .id();

    let mut transform = Transform::default();
    transform.translation.x = length / 2.0;

    commands.entity(empty).with_children(|parent| {
        parent
            .spawn((
                PbrBundle {
                    mesh: meshes.add(Mesh::from(x)),
                    material: materials.add(Color::rgb(1.0, 0.0, 0.0)),
                    transform,
                    visibility: Visibility::Visible,
                    ..default()
                },
                bevy::pbr::NotShadowCaster,
            ))
            .insert(Name::from("x-axis"));
        let mut transform = Transform::default();
        transform.translation.y = length / 2.0;
        parent
            .spawn((
                PbrBundle {
                    mesh: meshes.add(Mesh::from(y)),
                    material: materials.add(Color::rgb(0.0, 1.0, 0.0)),
                    transform,
                    visibility: Visibility::Visible,
                    ..default()
                },
                NotShadowCaster,
            ))
            .insert(Name::from("y-axis"));
        let mut transform = Transform::default();
        transform.translation.z = length / 2.0;
        parent
            .spawn((
                PbrBundle {
                    mesh: meshes.add(Mesh::from(z)),
                    material: materials.add(Color::rgb(0.0, 0.0, 1.0)),
                    transform,
                    visibility: Visibility::Visible,
                    ..default()
                },
                NotShadowCaster,
            ))
            .insert(Name::from("z-axis"));
    });
}
*/
