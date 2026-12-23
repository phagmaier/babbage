use godot::prelude::*;

struct BabbageExtension;

#[gdextension]
unsafe impl ExtensionLibrary for BabbageExtension {}

#[derive(GodotClass)]
#[class(no_init, base=RefCounted)]
struct Machine;

#[godot_api]
impl Machine {
    #[func]
    fn guess(input: f64, dial: f64) -> f64 {
        babbage_core::guess(input, dial)
    }
}
