//! CPU-only regression tests verifying zero heap allocations in steady-state
//! terrain and meshlet hot paths.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use horizon_client_render::mesher::meshlet::{self, MeshletDesc};
use horizon_client_render::mesher::packed;
use horizon_client_render::mesher::{OPAQUE_LAYER, Part, SectionMesh, Sides, TerrainVertex};

struct CountingAlloc;

thread_local! {
    static ARMED: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ARMED.with(|armed| {
            if armed.get() {
                ALLOCS.with(|count| count.set(count.get() + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ARMED.with(|armed| {
            if armed.get() {
                ALLOCS.with(|count| count.set(count.get() + 1));
            }
        });
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

fn assert_zero_allocs(label: &str, f: impl FnOnce()) {
    ALLOCS.with(|c| c.set(0));
    ARMED.with(|a| a.set(true));
    f();
    ARMED.with(|a| a.set(false));
    let count = ALLOCS.with(Cell::get);
    assert_eq!(
        count, 0,
        "{label}: expected 0 heap allocations in steady state, observed {count}"
    );
}

fn make_up_quad(x: u8, y: u8, z: u8, layer: u16) -> [TerrainVertex; 4] {
    let fx = f32::from(x);
    let fy = f32::from(y + 1);
    let fz = f32::from(z);
    let corners = [
        [fx, fy, fz],
        [fx, fy, fz + 1.0],
        [fx + 1.0, fy, fz + 1.0],
        [fx + 1.0, fy, fz],
    ];
    let uvs: [[f32; 2]; 4] = [[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]];
    std::array::from_fn(|i| TerrainVertex::new(corners[i], uvs[i], layer, 0xFFFF_FFFF, 0xF0F0))
}

fn make_sample_quads(count: usize) -> (Vec<TerrainVertex>, Vec<u32>) {
    let mut solid = Vec::with_capacity(count * 4);
    let mut tints = Vec::with_capacity(count);
    for i in 0..count {
        let x = (i % 16) as u8;
        let z = ((i / 16) % 16) as u8;
        let y = ((i / 256) % 15) as u8;
        let layer = if i % 7 == 0 {
            OPAQUE_LAYER + 1
        } else {
            OPAQUE_LAYER
        };
        solid.extend_from_slice(&make_up_quad(x, y, z, layer));
        tints.push(packed::WHITE);
    }
    (solid, tints)
}

#[test]
fn packed_layout_into_steady_state_zero_alloc() {
    let (solid, tints) = make_sample_quads(256);
    let mut out = Vec::new();
    // Warm up output capacity.
    packed::layout_into(&solid, &tints, &mut out);
    assert!(!out.is_empty());

    assert_zero_allocs("mesher::packed::layout_into", || {
        for _ in 0..16 {
            packed::layout_into(&solid, &tints, &mut out);
        }
    });
}

#[test]
fn build_section_meshlets_into_steady_state_zero_alloc() {
    let (solid, tints) = make_sample_quads(256);
    let sides = Sides::unsorted(256);
    let mut packed_records = Vec::new();
    packed::layout_into(&solid, &tints, &mut packed_records);

    let mut meshlets: Vec<MeshletDesc> = Vec::new();
    // Warm up output capacity.
    meshlet::build_section_meshlets_into(&sides, &solid, &packed_records, &mut meshlets);
    assert!(!meshlets.is_empty());

    assert_zero_allocs("mesher::meshlet::build_section_meshlets_into", || {
        for _ in 0..16 {
            meshlet::build_section_meshlets_into(&sides, &solid, &packed_records, &mut meshlets);
        }
    });
}

#[test]
fn sides_visibility_traversal_zero_alloc() {
    let sides = Sides::unsorted(256);
    let mut total = 0u32;
    assert_zero_allocs("mesher::sides::Sides::{visible,visible_from,every}", || {
        for _ in 0..32 {
            sides.visible([8.0, 20.0, 8.0], |_, len| total = total.wrapping_add(len));
            sides.visible_from([8.0, 20.0, 8.0], 0.0, Part::All, |_, len| {
                total = total.wrapping_add(len);
            });
            sides.every(Part::Opaque, |_, len| total = total.wrapping_add(len));
        }
    });
    assert!(total > 0);
}

#[test]
fn section_mesh_sort_solid_steady_state_zero_alloc() {
    meshlet::pack_meshlets(true);
    let (template_solid, _) = make_sample_quads(192);

    let mut mesh = SectionMesh::default();
    mesh.solid.extend_from_slice(&template_solid);
    // Warm up SectionMesh buffers and thread-local SORT_SCRATCH.
    mesh.sort_solid();
    assert!(!mesh.meshlets.is_empty());

    assert_zero_allocs("mesher::SectionMesh::sort_solid", || {
        for _ in 0..8 {
            mesh.solid.clear();
            mesh.solid.extend_from_slice(&template_solid);
            mesh.sort_solid();
        }
    });
}
