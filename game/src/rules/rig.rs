//! A fighter's skeleton as another's pose can be put on ([`ok_pak_common::rig`]).
use glam::Mat4;
use kumite_assets::Character;
use ok_pak_common::rig::{Joint, Rig};

fn joint(name: &str, t4: bool) -> Option<Joint> {
    use Joint::*;
    Some(if t4 {
        match name {
            "bone_012" => Hips,
            "bone_000" => Waist,
            "bone_001" => Chest,
            "bone_003" => Head,
            "bone_004" => CollarL,
            "bone_005" => ArmL,
            "bone_006" => ElbowL,
            "bone_007" => HandL,
            "bone_008" => CollarR,
            "bone_009" => ArmR,
            "bone_010" => ElbowR,
            "bone_011" => HandR,
            "bone_013" => ThighL,
            "bone_014" => KneeL,
            "bone_015" => FootL,
            "bone_016" => ToeL,
            "bone_017" => ThighR,
            "bone_018" => KneeR,
            "bone_019" => FootR,
            "bone_020" => ToeR,
            _ => return None,
        }
    } else {
        match name {
            "pelvis" => Hips,
            "root" => Waist,
            "chest" => Chest,
            "head" => Head,
            "clavicle_A" => CollarL,
            "upperarm_A" => ArmL,
            "forearm_A" => ElbowL,
            "hand_A" => HandL,
            "clavicle_B" => CollarR,
            "upperarm_B" => ArmR,
            "forearm_B" => ElbowR,
            "hand_B" => HandR,
            "thigh_A" => ThighL,
            "shin_A" => KneeL,
            "foot_A" => FootL,
            "thigh_B" => ThighR,
            "shin_B" => KneeR,
            "foot_B" => FootR,
            _ => return None,
        }
    })
}

/// `t4_scale`: a Tekken 4 fighter's, whose model is in millimetres, with how much of its size it keeps.
pub fn rig(c: &Character, t4_scale: Option<f32>) -> Rig {
    let units = t4_scale.map_or(1.0, |s| 0.001 * s);
    let local: Vec<_> = c.nodes.iter().map(|n| Mat4::from_rotation_translation(n.rotation, n.translation * units)).collect();
    Rig::from_local(&local, c.nodes.iter().map(|n| n.parent).collect(), c.nodes.iter().map(|n| joint(&n.name, t4_scale.is_some())).collect(), units)
}
