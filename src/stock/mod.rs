//! The stock recipes.

mod ants;
mod attention;
mod backtrack;
mod belousov;
mod cambrian;
mod cataclysm;
mod caterpillar;
mod caustic;
mod critter;
mod dandelion;
mod descent;
mod fireflies;
mod forge;
mod fortress;
mod frost;
mod gridlock;
mod half_life;
mod hi_fi;
mod kintsugi;
mod koi;
mod komorebi;
mod lava_lamp;
mod lfsr;
mod logit;
mod loom;
mod moth;
mod mycelium;
mod neon;
mod neuron;
mod orrery;
mod phyllotaxis;
mod popcorn;
mod prism;
mod quipu;
mod relay;
mod rubik;
mod sandpile;
mod supernova;
mod tectonic;
mod tetromino;
mod turing;
mod yo_yo;

use crate::recipe::Recipe;

const OPUS: &str = "Claude Opus 5.5";
const DEEPSEEK: &str = "DeepSeek V4.1 Flash 1017";
const USER: &str = "The User";
const GEMINI: &str = "Gemini";
const FABLE: &str = "Claude Fable 5.2";

/// The stock recipes, in the order a picker shows them.
pub static ROSTER: &[Recipe] = &[
    lava_lamp::RECIPE,
    critter::RECIPE,
    rubik::RECIPE,
    tetromino::RECIPE,
    forge::RECIPE,
    supernova::RECIPE,
    fireflies::RECIPE,
    neon::RECIPE,
    prism::RECIPE,
    turing::RECIPE,
    sandpile::RECIPE,
    quipu::RECIPE,
    relay::RECIPE,
    phyllotaxis::RECIPE,
    tectonic::RECIPE,
    lfsr::RECIPE,
    cambrian::RECIPE,
    moth::RECIPE,
    caterpillar::RECIPE,
    dandelion::RECIPE,
    komorebi::RECIPE,
    frost::RECIPE,
    yo_yo::RECIPE,
    fortress::RECIPE,
    hi_fi::RECIPE,
    kintsugi::RECIPE,
    orrery::RECIPE,
    belousov::RECIPE,
    loom::RECIPE,
    attention::RECIPE,
    logit::RECIPE,
    backtrack::RECIPE,
    caustic::RECIPE,
    gridlock::RECIPE,
    descent::RECIPE,
    mycelium::RECIPE,
    popcorn::RECIPE,
    neuron::RECIPE,
    koi::RECIPE,
    cataclysm::RECIPE,
    ants::RECIPE,
    half_life::RECIPE,
];

/// The stock recipe named `name`.
pub fn named(name: &str) -> Option<&'static Recipe> {
    ROSTER.iter().find(|recipe| recipe.name == name)
}
