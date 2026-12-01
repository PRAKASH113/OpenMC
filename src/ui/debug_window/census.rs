//! Counting the world's entities by what they are.
//!
//! Every entity lands in exactly one category: the first in [`CATEGORIES`]
//! whose component it has, or "other" if none match. The order of that list
//! is therefore a priority order — a chunk mesh has a `Transform` like
//! almost everything else, and it counts as a chunk mesh because that entry
//! comes first.
//!
//! The count walks *archetypes* (Bevy's groups of entities sharing the same
//! set of components), not entities: it asks each group which category its
//! component set falls in and adds the group's size. A world of thousands of
//! chunks is a few dozen groups, so this costs the same however big the
//! world is.

use bevy::ecs::archetype::Archetypes;
use bevy::ecs::component::{ComponentId, Components};
use bevy::ecs::observer::Observer;
use bevy::ecs::resource::IsResource;
use bevy::ecs::system::SystemIdMarker;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::window::Monitor;

use crate::player::Player;
use crate::render::WaterSurface;
use crate::world::ChunkPos;

/// One kind of entity the census tells apart.
pub(super) struct Category {
    /// What the debug window calls it.
    pub(super) label: &'static str,
    /// Looks up the component that puts an entity in this category. `None`
    /// until something with that component has existed.
    component: fn(&Components) -> Option<ComponentId>,
}

/// Every category, highest priority first. See the module docs.
pub(super) const CATEGORIES: [Category; 16] = [
    Category {
        label: "Chunk meshes",
        component: |components| components.valid_component_id::<ChunkPos>(),
    },
    Category {
        label: "Water surfaces",
        component: |components| components.valid_component_id::<WaterSurface>(),
    },
    Category {
        label: "Player",
        component: |components| components.valid_component_id::<Player>(),
    },
    Category {
        label: "Windows",
        component: |components| components.valid_component_id::<Window>(),
    },
    Category {
        label: "Monitors",
        component: |components| components.valid_component_id::<Monitor>(),
    },
    Category {
        label: "Cameras",
        component: |components| components.valid_component_id::<Camera>(),
    },
    Category {
        label: "Sun lights",
        component: |components| components.valid_component_id::<DirectionalLight>(),
    },
    Category {
        label: "Point lights",
        component: |components| components.valid_component_id::<PointLight>(),
    },
    Category {
        label: "Spot lights",
        component: |components| components.valid_component_id::<SpotLight>(),
    },
    Category {
        label: "UI text",
        component: |components| components.valid_component_id::<Text>(),
    },
    Category {
        label: "UI nodes",
        component: |components| components.valid_component_id::<Node>(),
    },
    Category {
        label: "Model meshes",
        component: |components| components.valid_component_id::<Mesh3d>(),
    },
    Category {
        label: "Model parts",
        component: |components| components.valid_component_id::<Transform>(),
    },
    Category {
        label: "Mouse pointers",
        component: |components| components.valid_component_id::<PointerId>(),
    },
    Category {
        label: "Observers",
        component: |components| components.valid_component_id::<Observer>(),
    },
    Category {
        label: "Stored systems",
        component: |components| components.valid_component_id::<SystemIdMarker>(),
    },
];

/// How many entities of each kind exist right now.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Census {
    /// One count per entry of [`CATEGORIES`], in the same order.
    pub(super) counts: [u32; CATEGORIES.len()],
    /// Entities matching no category.
    pub(super) other: u32,
    /// Entities Bevy keeps a resource in — one per resource. Counted apart:
    /// they are the engine's storage, not things in the game.
    pub(super) resources: u32,
}

impl Census {
    /// Every entity except the resource ones.
    pub(super) fn total(&self) -> u32 {
        self.counts.iter().sum::<u32>() + self.other
    }
}

/// Counts every entity in the world by category.
pub(super) fn take(archetypes: &Archetypes, components: &Components) -> Census {
    let resource = components.valid_component_id::<IsResource>();
    let ids = CATEGORIES.map(|category| (category.component)(components));

    let mut census = Census {
        counts: [0; CATEGORIES.len()],
        other: 0,
        resources: 0,
    };
    for archetype in archetypes.iter() {
        let size = archetype.len();
        if size == 0 {
            continue;
        }
        let has = |id: Option<ComponentId>| id.is_some_and(|id| archetype.contains(id));

        if has(resource) {
            census.resources += size;
        } else if let Some(index) = ids.iter().position(|&id| has(id)) {
            census.counts[index] += size;
        } else {
            census.other += size;
        }
    }
    census
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count_of(census: &Census, label: &str) -> u32 {
        let index = CATEGORIES
            .iter()
            .position(|category| category.label == label)
            .expect("the label names a category");
        census.counts[index]
    }

    fn census_of(world: &World) -> Census {
        take(world.archetypes(), world.components())
    }

    #[derive(Component)]
    struct Unknown;

    #[test]
    fn an_entity_counts_once_under_its_highest_priority_category() {
        let mut world = World::new();
        // A chunk mesh also has a `Transform`, which on its own would make
        // it a model part.
        world.spawn((ChunkPos { x: 0, y: 0, z: 0 }, Transform::default()));
        world.spawn(Transform::default());

        let census = census_of(&world);
        assert_eq!(count_of(&census, "Chunk meshes"), 1);
        assert_eq!(count_of(&census, "Model parts"), 1);
    }

    #[test]
    fn entities_of_the_same_kind_add_up_across_different_component_sets() {
        let mut world = World::new();
        world.spawn(ChunkPos { x: 0, y: 0, z: 0 });
        world.spawn((ChunkPos { x: 1, y: 0, z: 0 }, Unknown));

        assert_eq!(count_of(&census_of(&world), "Chunk meshes"), 2);
    }

    #[test]
    fn an_entity_matching_no_category_counts_as_other() {
        let mut world = World::new();
        let before = census_of(&world).other;
        world.spawn(Unknown);

        assert_eq!(census_of(&world).other, before + 1);
    }

    #[test]
    fn resources_are_counted_apart_from_the_total() {
        #[derive(Resource)]
        struct Setting;

        let mut world = World::new();
        let before = census_of(&world);
        world.insert_resource(Setting);
        let after = census_of(&world);

        assert_eq!(after.resources, before.resources + 1);
        assert_eq!(after.total(), before.total());
    }

    #[test]
    fn the_total_is_every_category_plus_other() {
        let mut world = World::new();
        let before = census_of(&world).total();
        world.spawn(ChunkPos { x: 0, y: 0, z: 0 });
        world.spawn(Unknown);

        assert_eq!(census_of(&world).total(), before + 2);
    }
}
