use std::panic;

fn main() {
    println!("--- Testing Panic Strategy ---");
    
    let result = panic::catch_unwind(|| {
        println!("Triggering panic...");
        panic!("This is a deliberate panic!");
    });

    if result.is_err() {
        println!("SUCCESS: Caught the panic (Strategy: UNWIND)");
    } else {
        println!("FAILED: Did not catch the panic (this shouldn't happen unless there was no panic)");
    }
}
