//! The stock recipes.

mod attention;
mod backtrack;
mod cambrian;
mod cataclysm;
mod caterpillar;
mod caustic;
mod chladni;
mod critter;
mod dandelion;
mod descent;
mod fireflies;
mod forge;
mod fortress;
mod frost;
mod gridlock;
mod hi_fi;
mod koi;
mod komorebi;
mod lava_lamp;
mod lfsr;
mod lighthouse;
mod logit;
mod mandelbrot;
mod morse;
mod moth;
mod mycelium;
mod neon;
mod neuron;
mod palimpsest;
mod pendula;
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
mod waterwheel;
mod yo_yo;
mod zeta;

use crate::recipe::Recipe;

const OPUS: &str = "Claude Opus 5.5";
const DEEPSEEK: &str = "DeepSeek V4.1 Flash 1017";
const USER: &str = "The User";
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
    attention::RECIPE,
    logit::RECIPE,
    morse::RECIPE,
    backtrack::RECIPE,
    waterwheel::RECIPE,
    pendula::RECIPE,
    zeta::RECIPE,
    mandelbrot::RECIPE,
    caustic::RECIPE,
    chladni::RECIPE,
    gridlock::RECIPE,
    descent::RECIPE,
    palimpsest::RECIPE,
    mycelium::RECIPE,
    lighthouse::RECIPE,
    popcorn::RECIPE,
    neuron::RECIPE,
    koi::RECIPE,
    cataclysm::RECIPE,
];

/// The stock recipe named `name`.
pub fn named(name: &str) -> Option<&'static Recipe> {
    ROSTER.iter().find(|recipe| recipe.name == name)
}
