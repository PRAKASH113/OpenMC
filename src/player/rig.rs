//! The player model's skeleton, and binding its meshes to it.
//!
//! The model comes from Blockbench with twelve bones (an armature) and six
//! box-shaped meshes, but no skin weights: nothing in the file says which
//! bone moves which vertex. This module supplies them in code when the model
//! loads, so the meshes bend at the joints as one body instead of hinging as
//! separate parts.
//!
//! Every mesh is cut into rings at its joints, and the rule is simple:
//!
//! - a vertex between two rings belongs wholly to that segment's bone;
//! - a vertex on a joint ring is shared half and half between the bones
//!   above and below it, which is what makes the surface fold there rather
//!   than tear open;
//! - the top ring of a leg or arm is shared with the body bone it hangs
//!   from, so the limb stays attached when it swings.
//!
//! [`MESH_RIGS`] is that rule written out per mesh, in model pixels
//! (16 per block, as drawn in Blockbench). If the model gains a cut, it
//! gains a ring here.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::ecs::system::SystemParam;
use bevy::mesh::VertexAttributeValues;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::*;
use bevy::world_serialization::WorldInstanceReady;

use super::{Figure, Player};

/// Model pixels per block: Blockbench's units, used by [`MESH_RIGS`].
const PIXELS_PER_BLOCK: f32 = 16.0;

/// How close, in model pixels, a vertex must be to a ring's height to count
/// as on it.
const RING_TOLERANCE: f32 = 0.01;

/// The name of the node holding every bone in the exported model.
const ARMATURE_NODE: &str = "armature";

/// One bone of the player's skeleton.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub(crate) enum Bone {
    Pelvis,
    Spine,
    Chest,
    Head,
    ShoulderL,
    ElbowL,
    ShoulderR,
    ElbowR,
    HipL,
    KneeL,
    HipR,
    KneeR,
}

impl Bone {
    /// Every bone, in the order the skin lists its joints. A vertex's joint
    /// indices point into this list.
    pub(crate) const ALL: [Bone; 12] = [
        Bone::Pelvis,
        Bone::Spine,
        Bone::Chest,
        Bone::Head,
        Bone::ShoulderL,
        Bone::ElbowL,
        Bone::ShoulderR,
        Bone::ElbowR,
        Bone::HipL,
        Bone::KneeL,
        Bone::HipR,
        Bone::KneeR,
    ];

    /// The bone's node name in `assets/models/player.glb`.
    fn node_name(self) -> &'static str {
        match self {
            Bone::Pelvis => "Pelvis",
            Bone::Spine => "Spine",
            Bone::Chest => "Chest",
            Bone::Head => "Head",
            Bone::ShoulderL => "ShoulderL",
            Bone::ElbowL => "ElbowL",
            Bone::ShoulderR => "ShoulderR",
            Bone::ElbowR => "ElbowR",
            Bone::HipL => "HipL",
            Bone::KneeL => "KneeL",
            Bone::HipR => "HipR",
            Bone::KneeR => "KneeR",
        }
    }

    fn from_node_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|bone| bone.node_name() == name)
    }

    /// This bone's place in [`Bone::ALL`], as a skin joint index.
    pub(crate) fn joint_index(self) -> u16 {
        Self::ALL
            .iter()
            .position(|&bone| bone == self)
            .unwrap_or_default() as u16
    }
}

/// Marks a bone's entity, so animation can find and move it.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Joint {
    pub(crate) bone: Bone,
    /// The body this bone belongs to, so animating one body never moves
    /// another's bones.
    pub(crate) body: Entity,
    /// Where the bone sits relative to its parent at rest, as exported.
    /// Animation offsets from this; every bone rests at no rotation.
    pub(crate) rest: Vec3,
}

/// A cut through a mesh where it bends, with the bones on either side.
struct Ring {
    /// Height of the cut, in model pixels from the feet.
    y: f32,
    /// The bone that moves everything above this ring.
    upper: Bone,
    /// The bone that moves everything below it.
    lower: Bone,
}

/// How one mesh's vertices are shared out between bones.
struct MeshRig {
    /// The mesh's node name in the model.
    mesh: &'static str,
    /// Its rings, highest first.
    rings: &'static [Ring],
    /// The bone for everything below the last ring — or for the whole mesh,
    /// if it has no rings.
    lowest: Bone,
}

/// The weight rule for each of the model's six meshes. Heights match the
/// cuts in the Blockbench model.
const MESH_RIGS: [MeshRig; 7] = [
    MeshRig {
        mesh: "Torso",
        rings: &[
            Ring {
                y: 20.0,
                upper: Bone::Chest,
                lower: Bone::Spine,
            },
            Ring {
                y: 16.0,
                upper: Bone::Spine,
                lower: Bone::Pelvis,
            },
        ],
        lowest: Bone::Pelvis,
    },
    MeshRig {
        mesh: "LegL",
        rings: &[
            Ring {
                y: 12.0,
                upper: Bone::Pelvis,
                lower: Bone::HipL,
            },
            Ring {
                y: 6.0,
                upper: Bone::HipL,
                lower: Bone::KneeL,
            },
        ],
        lowest: Bone::KneeL,
    },
    MeshRig {
        mesh: "LegR",
        rings: &[
            Ring {
                y: 12.0,
                upper: Bone::Pelvis,
                lower: Bone::HipR,
            },
            Ring {
                y: 6.0,
                upper: Bone::HipR,
                lower: Bone::KneeR,
            },
        ],
        lowest: Bone::KneeR,
    },
    MeshRig {
        mesh: "ArmL",
        rings: &[
            Ring {
                y: 24.0,
                upper: Bone::Chest,
                lower: Bone::ShoulderL,
            },
            Ring {
                y: 18.0,
                upper: Bone::ShoulderL,
                lower: Bone::ElbowL,
            },
        ],
        lowest: Bone::ElbowL,
    },
    MeshRig {
        mesh: "ArmR",
        rings: &[
            Ring {
                y: 24.0,
                upper: Bone::Chest,
                lower: Bone::ShoulderR,
            },
            Ring {
                y: 18.0,
                upper: Bone::ShoulderR,
                lower: Bone::ElbowR,
            },
        ],
        lowest: Bone::ElbowR,
    },
    // The head mesh shares its name with the head bone in the current
    // export; `HeadMesh` is what it's meant to be called. Bones are only
    // looked for inside the armature, so the two can't be confused.
    MeshRig {
        mesh: "Head",
        rings: &[],
        lowest: Bone::Head,
    },
    MeshRig {
        mesh: "HeadMesh",
        rings: &[],
        lowest: Bone::Head,
    },
];

/// The weight rule for the mesh node called `name`, if it's one of ours.
fn mesh_rig(name: &str) -> Option<&'static MeshRig> {
    MESH_RIGS.iter().find(|rig| rig.mesh == name)
}

/// Which bones move a vertex at height `y` (model pixels), and how much
/// each: two `(bone, weight)` pairs summing to `1`.
fn vertex_weights(rig: &MeshRig, y: f32) -> [(Bone, f32); 2] {
    for ring in rig.rings {
        if (y - ring.y).abs() <= RING_TOLERANCE {
            return [(ring.upper, 0.5), (ring.lower, 0.5)];
        }
        if y > ring.y {
            return [(ring.upper, 1.0), (ring.upper, 0.0)];
        }
    }
    [(rig.lowest, 1.0), (rig.lowest, 0.0)]
}

/// The entities the player model is spawned on: the player and menu figures.
type Body = Or<(With<Player>, With<Figure>)>;

/// Binds the player model's meshes to its skeleton once the model is in the
/// world: tags every bone with [`Joint`], gives every mesh skin weights and
/// bind poses, and swaps in the skinned copy. An observer, so it runs once
/// per load, for the player and for a menu [`Figure`] alike.
pub(super) fn rig_player_model(
    ready: On<WorldInstanceReady>,
    mut commands: Commands,
    bodies: Query<(), Body>,
    tree: ModelTree,
    mesh_handles: Query<&Mesh3d>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bindposes: ResMut<Assets<SkinnedMeshInverseBindposes>>,
) {
    let root = ready.entity;
    if !bodies.contains(root) {
        return;
    }
    let Some(joints) = tree.find_joints(root) else {
        warn!("player: the model is missing some of its 12 bones; it won't bend");
        return;
    };
    for (&bone, &entity) in Bone::ALL.iter().zip(&joints) {
        let rest = tree.rest_translation(entity);
        commands.entity(entity).insert(Joint {
            bone,
            body: root,
            rest,
        });
    }
    let joint_from_model: Vec<Mat4> = joints
        .iter()
        .map(|&joint| tree.model_from(root, joint).inverse())
        .collect();

    let mut rigged = 0;
    for entity in tree.children.iter_descendants(root) {
        let Ok(Mesh3d(handle)) = mesh_handles.get(entity) else {
            continue;
        };
        let Some(rig) = tree.mesh_node_name(entity).and_then(mesh_rig) else {
            continue;
        };
        let Some(mesh) = meshes.get(handle) else {
            warn!("player: the {} mesh hasn't loaded; it won't bend", rig.mesh);
            continue;
        };
        let model_from_mesh = tree.model_from(root, entity);
        let Some(skinned) = skin(mesh, rig, model_from_mesh) else {
            warn!("player: the {} mesh has no vertex positions", rig.mesh);
            continue;
        };
        let inverse_bindposes: Vec<Mat4> = joint_from_model
            .iter()
            .map(|joint_from_model| *joint_from_model * model_from_mesh)
            .collect();
        commands.entity(entity).insert((
            Mesh3d(meshes.add(skinned)),
            SkinnedMesh {
                inverse_bindposes: bindposes.add(inverse_bindposes),
                joints: joints.clone(),
            },
            // The rest-pose bounds Bevy would cull by stop fitting once the
            // limbs swing, and there's only ever one body in view.
            NoFrustumCulling,
        ));
        rigged += 1;
    }
    info!(
        "player: rigged {rigged} meshes to a {}-bone skeleton",
        joints.len()
    );
}

/// Read access to a freshly spawned model's entity tree.
///
/// Transforms are composed by hand rather than read from `GlobalTransform`:
/// the model was spawned this frame, so propagation hasn't reached it yet.
#[derive(SystemParam)]
pub(super) struct ModelTree<'w, 's> {
    children: Query<'w, 's, &'static Children>,
    names: Query<'w, 's, &'static Name>,
    parents: Query<'w, 's, &'static ChildOf>,
    transforms: Query<'w, 's, &'static Transform>,
}

impl ModelTree<'_, '_> {
    /// Every bone's entity, in [`Bone::ALL`] order, or `None` if any is
    /// missing. Only the armature is searched, so a mesh sharing a bone's
    /// name is never mistaken for it.
    fn find_joints(&self, root: Entity) -> Option<Vec<Entity>> {
        let armature = self
            .children
            .iter_descendants(root)
            .find(|&entity| self.name(entity) == Some(ARMATURE_NODE))?;
        let mut found = [None; Bone::ALL.len()];
        for entity in self.children.iter_descendants(armature) {
            if let Some(bone) = self.name(entity).and_then(Bone::from_node_name) {
                found[bone.joint_index() as usize] = Some(entity);
            }
        }
        found.into_iter().collect()
    }

    /// The name of the model node a mesh entity belongs to. Bevy puts each
    /// mesh on a child of its node, so this is the parent's name.
    fn mesh_node_name(&self, mesh_entity: Entity) -> Option<&str> {
        let parent = self.parents.get(mesh_entity).ok()?.parent();
        self.name(parent)
    }

    /// Where `entity` sits relative to its parent, as loaded.
    fn rest_translation(&self, entity: Entity) -> Vec3 {
        self.transforms
            .get(entity)
            .map_or(Vec3::ZERO, |transform| transform.translation)
    }

    fn name(&self, entity: Entity) -> Option<&str> {
        self.names.get(entity).ok().map(Name::as_str)
    }

    /// `entity`'s transform relative to the model `root`: its own transform
    /// composed with every ancestor's, stopping below the root.
    fn model_from(&self, root: Entity, entity: Entity) -> Mat4 {
        let mut matrix = Mat4::IDENTITY;
        let mut current = entity;
        while current != root {
            if let Ok(transform) = self.transforms.get(current) {
                matrix = transform.to_matrix() * matrix;
            }
            let Ok(parent) = self.parents.get(current) else {
                break;
            };
            current = parent.parent();
        }
        matrix
    }
}

/// A copy of `mesh` with skin weights from `rig`. `model_from_mesh` places
/// its vertices in the model, where the ring heights are measured.
fn skin(mesh: &Mesh, rig: &MeshRig, model_from_mesh: Mat4) -> Option<Mesh> {
    let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return None;
    };
    let (indices, weights): (Vec<[u16; 4]>, Vec<[f32; 4]>) = positions
        .iter()
        .map(|&position| {
            let y = model_from_mesh.transform_point3(Vec3::from(position)).y * PIXELS_PER_BLOCK;
            let [(a, weight_a), (b, weight_b)] = vertex_weights(rig, y);
            (
                [a.joint_index(), b.joint_index(), 0, 0],
                [weight_a, weight_b, 0.0, 0.0],
            )
        })
        .unzip();

    let mut skinned = mesh.clone();
    skinned.insert_attribute(
        Mesh::ATTRIBUTE_JOINT_INDEX,
        VertexAttributeValues::Uint16x4(indices),
    );
    skinned.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, weights);
    Some(skinned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig(name: &str) -> &'static MeshRig {
        mesh_rig(name).expect("a mesh the model has")
    }

    #[test]
    fn every_bone_round_trips_through_its_node_name() {
        for bone in Bone::ALL {
            assert_eq!(Bone::from_node_name(bone.node_name()), Some(bone));
        }
        assert_eq!(Bone::from_node_name("armature"), None);
    }

    #[test]
    fn joint_indices_follow_the_order_of_all_bones() {
        for (index, bone) in Bone::ALL.iter().enumerate() {
            assert_eq!(bone.joint_index() as usize, index);
        }
    }

    #[test]
    fn a_knee_ring_is_shared_between_thigh_and_shin() {
        assert_eq!(
            vertex_weights(rig("LegL"), 6.0),
            [(Bone::HipL, 0.5), (Bone::KneeL, 0.5)]
        );
    }

    #[test]
    fn a_legs_top_ring_stays_attached_to_the_pelvis() {
        assert_eq!(
            vertex_weights(rig("LegR"), 12.0),
            [(Bone::Pelvis, 0.5), (Bone::HipR, 0.5)]
        );
    }

    #[test]
    fn the_foot_belongs_wholly_to_the_shin() {
        assert_eq!(vertex_weights(rig("LegL"), 0.0)[0], (Bone::KneeL, 1.0));
    }

    #[test]
    fn an_arms_top_ring_stays_attached_to_the_chest() {
        assert_eq!(
            vertex_weights(rig("ArmL"), 24.0),
            [(Bone::Chest, 0.5), (Bone::ShoulderL, 0.5)]
        );
    }

    #[test]
    fn the_torso_bends_at_both_cuts_and_is_rigid_at_its_ends() {
        let torso = rig("Torso");
        assert_eq!(vertex_weights(torso, 24.0)[0], (Bone::Chest, 1.0));
        assert_eq!(
            vertex_weights(torso, 20.0),
            [(Bone::Chest, 0.5), (Bone::Spine, 0.5)]
        );
        assert_eq!(
            vertex_weights(torso, 16.0),
            [(Bone::Spine, 0.5), (Bone::Pelvis, 0.5)]
        );
        assert_eq!(vertex_weights(torso, 12.0)[0], (Bone::Pelvis, 1.0));
    }

    #[test]
    fn the_head_is_rigid() {
        for y in [24.0, 28.0, 32.0] {
            assert_eq!(vertex_weights(rig("Head"), y)[0], (Bone::Head, 1.0));
        }
    }

    #[test]
    fn every_vertex_weight_sums_to_one() {
        for rig in &MESH_RIGS {
            for y in 0..=32 {
                let [(_, a), (_, b)] = vertex_weights(rig, y as f32);
                assert!((a + b - 1.0).abs() < 1e-6, "{} at {y}", rig.mesh);
            }
        }
    }

    #[test]
    fn unknown_meshes_get_no_rig() {
        assert!(mesh_rig("Sword").is_none());
    }
}
