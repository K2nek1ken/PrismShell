#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Full;

// prismshell (patch 17): a true circle: always half the shorter side, untouched by the radius scale (records, dots, avatars)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Round;

// prismshell (patch 17): an object's own radius (a cassette's corners): the equal radius leaves it alone, like Round
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Own(pub f32);
