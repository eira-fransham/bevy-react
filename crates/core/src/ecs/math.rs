//! Bevy's vectors, which TypeScript sees as arrays: `[x, y, z]`.

use bevy::prelude::*;

use super::ReactValue;

macro_rules! arrays {
    ($($vector:ident: [$item:ty; $len:literal]),* $(,)?) => {
        $(impl ReactValue for $vector {
            type As = [$item; $len];

            fn to_react(&self) -> Self::As {
                self.to_array()
            }

            fn from_react(items: Self::As) -> Result<Self, String> {
                Ok(Self::from_array(items))
            }
        })*
    };
}

arrays! {
    Vec2: [f32; 2],
    Vec3: [f32; 3],
    Vec4: [f32; 4],
    IVec2: [i32; 2],
    IVec3: [i32; 3],
    IVec4: [i32; 4],
    UVec2: [u32; 2],
    UVec3: [u32; 3],
    UVec4: [u32; 4],
    Quat: [f32; 4],
}
