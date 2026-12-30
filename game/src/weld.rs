//! A Tekken 4 arena's meshes with each vertex once. The pack has three for every triangle, and what moves is sent
//! again each frame: Jungle's stream is 73,728 of them, 15,552 different ones.
use ok_pak_assets::{Mesh, Vertex};
use std::collections::HashMap;

/// `m` drawn as before, its same vertices (to the bit) made one.
pub fn weld(m: &mut Mesh) {
    let mut seen: HashMap<[u32; 17], u32> = HashMap::with_capacity(m.vertices.len() / 2);
    let mut kept: Vec<Vertex> = Vec::with_capacity(m.vertices.len() / 2);
    let to: Vec<u32> = (m.vertices.iter())
        .map(|v| {
            let mut key = [0; 17];
            let parts = v.pos.iter().chain(&v.uv).chain(&v.color).chain(&v.cell).chain(&v.normal);
            key.iter_mut().zip(parts).for_each(|(k, f)| *k = f.to_bits());
            *seen.entry(key).or_insert_with(|| {
                kept.push(*v);
                kept.len() as u32 - 1
            })
        })
        .collect();
    // (an index past the vertices is left alone: as wrong as it was)
    if m.indices.iter().any(|&i| i as usize >= to.len()) {
        return;
    }
    m.indices.iter_mut().for_each(|i| *i = to[*i as usize]);
    kept.shrink_to_fit();
    m.vertices = kept;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh(vertices: Vec<Vertex>, indices: Vec<u32>) -> Mesh {
        Mesh { texture: 0, vertices, indices, motion: None, blend: 0, fade: None, scroll: [0.0; 2], scale: [1.0; 2], frames: None, brk: None, order: None, chunk: None, doa2_light: None, doa2_list: 0 }
    }

    #[test]
    fn a_quad_keeps_its_corners() {
        let v = |x: f32, y: f32, u: f32| Vertex { pos: [x, y, 0.0], uv: [u, 0.0], ..Default::default() };
        // (the last corner stands where the first does, with other texture coordinates)
        let old = vec![v(0.0, 0.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(1.0, 0.0, 0.0), v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0)];
        let mut m = mesh(old.clone(), (0..6).collect());
        weld(&mut m);
        assert_eq!((m.vertices.len(), &m.indices), (4, &vec![0, 1, 2, 1, 2, 3]));
        for (&i, o) in m.indices.iter().zip(&old) {
            let n = m.vertices[i as usize];
            assert_eq!((n.pos, n.uv), (o.pos, o.uv));
        }
    }

    #[test]
    fn a_wrong_index_changes_nothing() {
        let mut m = mesh(vec![Vertex::default(); 3], vec![0, 1, 7]);
        weld(&mut m);
        assert_eq!((m.vertices.len(), m.indices), (3, vec![0, 1, 7]));
    }
}
